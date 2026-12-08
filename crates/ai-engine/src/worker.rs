use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use parking_lot::RwLock;
use shared_types::{
    AiConfig, CorrectRequest, InferenceEvent, InferenceMetrics, Language, RunaError, Tone,
    TranslateRequest, WritingContext,
};
use shared_utils::{apply_french_typography, trim_model_output};
use tokio::sync::broadcast;
use tracing::{info, warn};

use crate::cache::{InferenceCache, cache_key};
use crate::prompts::{self, PromptBundle};

#[derive(Debug)]
pub enum Job {
    Correct(CorrectRequest),
    Translate(TranslateRequest),
    Cancel { generation_id: u64 },
}

/// Résultat d'une génération côté backend.
#[derive(Debug)]
pub enum GenerateOutcome {
    Completed {
        text: String,
        metrics: InferenceMetrics,
    },
    Cancelled,
}

/// Action demandée par la boucle worker à la session backend active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionAction {
    Continue,
    ReloadOrUnload,
}

/// Paramètres d'une requête de génération transmise au backend.
pub struct GenerateParams<'a> {
    pub prompt: &'a PromptBundle,
    pub temperature: f32,
    pub max_tokens: u32,
    pub generation_id: u64,
    pub active_id: &'a AtomicU64,
    pub speculative_lookup: bool,
    pub is_faithful: bool,
    pub is_concise: bool,
}

/// Session d'inférence active conservant modèle et KV cache en mémoire.
pub trait InferenceSession {
    fn generate(
        &mut self,
        params: GenerateParams<'_>,
        on_token: &mut dyn FnMut(&str),
    ) -> Result<GenerateOutcome, RunaError>;
}

/// Backend d'inférence — appelé uniquement depuis `llm-worker`.
pub trait InferenceBackend: Send + 'static {
    fn ensure_loaded(&mut self, config: &AiConfig) -> Result<(), RunaError>;
    fn unload(&mut self);
    fn generate(
        &mut self,
        params: GenerateParams<'_>,
        on_token: &mut dyn FnMut(&str),
    ) -> Result<GenerateOutcome, RunaError>;

    fn supports_gpu_offload(&self) -> bool {
        false
    }

    fn run_session(
        &mut self,
        config: &AiConfig,
        on_ready: &mut dyn FnMut(&mut dyn InferenceSession) -> SessionAction,
    ) -> Result<(), RunaError> {
        self.ensure_loaded(config)?;
        struct FallbackSession<'b, B: InferenceBackend + ?Sized>(&'b mut B);
        impl<B: InferenceBackend + ?Sized> InferenceSession for FallbackSession<'_, B> {
            fn generate(
                &mut self,
                params: GenerateParams<'_>,
                on_token: &mut dyn FnMut(&str),
            ) -> Result<GenerateOutcome, RunaError> {
                self.0.generate(params, on_token)
            }
        }
        let mut session = FallbackSession(self);
        while on_ready(&mut session) == SessionAction::Continue {}
        self.unload();
        Ok(())
    }
}

/// Backend par défaut tant que la feature `llama` est inactive.
#[derive(Debug, Default)]
pub struct UnsupportedBackend;

impl InferenceBackend for UnsupportedBackend {
    fn ensure_loaded(&mut self, _config: &AiConfig) -> Result<(), RunaError> {
        Ok(())
    }

    fn unload(&mut self) {}

    fn generate(
        &mut self,
        _params: GenerateParams<'_>,
        _on_token: &mut dyn FnMut(&str),
    ) -> Result<GenerateOutcome, RunaError> {
        Err(RunaError::unsupported(
            "inférence inactive — relancez avec --features llama (scripts : .\\scripts\\dev.ps1 sans -NoLlama)",
        ))
    }
}

pub struct LlmWorker {
    job_tx: mpsc::Sender<Job>,
    events: broadcast::Sender<InferenceEvent>,
    active_generation: Arc<AtomicU64>,
}

impl LlmWorker {
    pub fn spawn(backend: Box<dyn InferenceBackend>, config: Arc<RwLock<AiConfig>>) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<Job>();
        let (events, _) = broadcast::channel(256);
        let active_generation = Arc::new(AtomicU64::new(0));

        let events_thread = events.clone();
        let active = Arc::clone(&active_generation);

        if let Err(err) = std::thread::Builder::new()
            .name("llm-worker".into())
            .spawn(move || worker_loop(job_rx, backend, config, events_thread, active))
        {
            warn!(?err, "échec spawn llm-worker");
        }

        Self {
            job_tx,
            events,
            active_generation,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<InferenceEvent> {
        self.events.subscribe()
    }

    pub fn enqueue(&self, job: Job) -> Result<(), RunaError> {
        match &job {
            Job::Correct(req) => {
                self.active_generation
                    .store(req.generation_id, Ordering::SeqCst);
            }
            Job::Translate(req) => {
                self.active_generation
                    .store(req.generation_id, Ordering::SeqCst);
            }
            Job::Cancel { .. } => {}
        }
        self.job_tx.send(job).map_err(|_| RunaError::Internal {
            message: "llm-worker canal fermé".into(),
        })
    }

    pub fn cancel_current(&self) -> Result<(), RunaError> {
        let id = self.active_generation.swap(0, Ordering::SeqCst);
        self.job_tx
            .send(Job::Cancel { generation_id: id })
            .map_err(|_| RunaError::Internal {
                message: "llm-worker canal fermé".into(),
            })
    }

    /// `true` si une génération est en cours (MAJ ne doit pas redémarrer sans accord).
    pub fn is_busy(&self) -> bool {
        self.active_generation.load(Ordering::SeqCst) != 0
    }

    #[cfg(test)]
    pub fn active_generation(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.active_generation)
    }
}

struct PreparedJob {
    generation_id: u64,
    prompt: PromptBundle,
    temperature: f32,
    max_tokens: u32,
    speculative_lookup: bool,
    is_faithful: bool,
    is_concise: bool,
    is_correct: bool,
    french_typography: bool,
    cache_key: String,
    model_sig: (String, u32, i32),
}

enum JobResolution {
    Handled,
    NeedsInference(PreparedJob),
}

fn prepare_job(
    job: Job,
    config: &Arc<RwLock<AiConfig>>,
    events: &broadcast::Sender<InferenceEvent>,
    active: &Arc<AtomicU64>,
    cache: &mut InferenceCache,
) -> JobResolution {
    match job {
        Job::Cancel { generation_id } => {
            active.store(0, Ordering::SeqCst);
            let _ = events.send(InferenceEvent::Cancelled { generation_id });
            JobResolution::Handled
        }
        Job::Correct(req) => prepare_inference_job(
            req.generation_id,
            true,
            req.text,
            Some(req.tone),
            Some(req.context),
            req.custom_tone_id,
            None,
            None,
            config,
            events,
            active,
            cache,
        ),
        Job::Translate(req) => prepare_inference_job(
            req.generation_id,
            false,
            req.text,
            None,
            None,
            None,
            Some(req.source),
            Some(req.target),
            config,
            events,
            active,
            cache,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn prepare_inference_job(
    generation_id: u64,
    is_correct: bool,
    user_text: String,
    tone: Option<Tone>,
    context: Option<WritingContext>,
    custom_tone_id: Option<String>,
    source: Option<Language>,
    target: Option<Language>,
    config: &Arc<RwLock<AiConfig>>,
    events: &broadcast::Sender<InferenceEvent>,
    active: &Arc<AtomicU64>,
    cache: &mut InferenceCache,
) -> JobResolution {
    if active.load(Ordering::SeqCst) != generation_id {
        let _ = events.send(InferenceEvent::Cancelled { generation_id });
        return JobResolution::Handled;
    }

    if user_text.trim().is_empty() {
        let _ = events.send(InferenceEvent::Started { generation_id });
        let _ = events.send(InferenceEvent::Done {
            generation_id,
            full_text: user_text,
            metrics: Some(InferenceMetrics {
                from_cache: true,
                ..InferenceMetrics::default()
            }),
        });
        let _ = active.compare_exchange(generation_id, 0, Ordering::SeqCst, Ordering::SeqCst);
        return JobResolution::Handled;
    }

    let snap = config.read().clone();
    let custom_instruction = if is_correct {
        custom_tone_id.as_deref().and_then(|id| {
            snap.custom_tones
                .iter()
                .find(|ct| ct.id == id)
                .map(|ct| ct.prompt_instructions.clone())
        })
    } else {
        None
    };
    let has_custom = custom_instruction
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    let resolved_tone = tone.unwrap_or(Tone::Faithful);
    let is_faithful = is_correct && resolved_tone == Tone::Faithful && !has_custom;
    let is_concise = is_correct && resolved_tone == Tone::Concise && !has_custom;
    let effective_context = if is_correct {
        Some(if is_faithful {
            WritingContext::General
        } else {
            context.unwrap_or(WritingContext::General)
        })
    } else {
        None
    };
    let cache_tone = if is_correct && !has_custom {
        Some(resolved_tone)
    } else {
        None
    };

    let key = cache_key(
        &snap.model_path,
        if is_correct { "correct" } else { "translate" },
        cache_tone,
        effective_context,
        custom_instruction.as_deref(),
        source,
        target,
        is_correct && snap.french_typography,
        &user_text,
    );

    if let Some(cached) = cache.get(&key) {
        let _ = events.send(InferenceEvent::Started { generation_id });
        let _ = events.send(InferenceEvent::Done {
            generation_id,
            full_text: cached,
            metrics: Some(InferenceMetrics {
                from_cache: true,
                ..InferenceMetrics::default()
            }),
        });
        let _ = active.compare_exchange(generation_id, 0, Ordering::SeqCst, Ordering::SeqCst);
        return JobResolution::Handled;
    }

    let (prompt, temperature, speculative_lookup) = if is_correct {
        let temp = if is_faithful {
            0.0
        } else if has_custom {
            snap.temperature_correct.clamp(0.0, 0.25)
        } else {
            match resolved_tone {
                Tone::Faithful => 0.0,
                Tone::Concise => snap.temperature_correct.clamp(0.0, 0.12),
                Tone::Fluid | Tone::Formal | Tone::Friendly => {
                    snap.temperature_correct.clamp(0.0, 0.18)
                }
            }
        };
        let prompt = prompts::correction_prompt(
            resolved_tone,
            effective_context.unwrap_or(WritingContext::General),
            custom_instruction.as_deref(),
            &user_text,
        );
        (
            prompt,
            temp,
            snap.prompt_lookup_speculation && is_faithful,
        )
    } else {
        let src = source.unwrap_or(Language::Auto);
        let tgt = target.unwrap_or(Language::En);
        let prompt = prompts::translation_prompt(src, tgt, &user_text);
        (prompt, snap.temperature_translate, false)
    };

    let model_sig = (snap.model_path.clone(), snap.n_ctx, snap.n_gpu_layers);

    JobResolution::NeedsInference(PreparedJob {
        generation_id,
        prompt,
        temperature,
        max_tokens: snap.max_tokens,
        speculative_lookup,
        is_faithful,
        is_concise,
        is_correct,
        french_typography: snap.french_typography,
        cache_key: key,
        model_sig,
    })
}

fn execute_prepared(
    session: &mut dyn InferenceSession,
    job: PreparedJob,
    events: &broadcast::Sender<InferenceEvent>,
    active: &Arc<AtomicU64>,
    cache: &mut InferenceCache,
) {
    let generation_id = job.generation_id;
    if active.load(Ordering::SeqCst) != generation_id {
        let _ = events.send(InferenceEvent::Cancelled { generation_id });
        return;
    }

    let params = GenerateParams {
        prompt: &job.prompt,
        temperature: job.temperature,
        max_tokens: job.max_tokens,
        generation_id,
        active_id: active,
        speculative_lookup: job.speculative_lookup,
        is_faithful: job.is_faithful,
        is_concise: job.is_concise,
    };

    let outcome = session.generate(params, &mut |token| {
        let _ = events.send(InferenceEvent::Token {
            generation_id,
            text: token.to_string(),
        });
    });

    match outcome {
        Ok(GenerateOutcome::Completed { text, metrics }) => {
            let trimmed = trim_model_output(&text);
            let final_text = if job.is_correct && job.french_typography {
                apply_french_typography(&trimmed)
            } else {
                trimmed
            };
            cache.insert(job.cache_key, final_text.clone());
            let _ = events.send(InferenceEvent::Done {
                generation_id,
                full_text: final_text,
                metrics: Some(metrics),
            });
        }
        Ok(GenerateOutcome::Cancelled) => {
            let _ = events.send(InferenceEvent::Cancelled { generation_id });
        }
        Err(err) => {
            warn!(?err, "génération échouée");
            let _ = events.send(InferenceEvent::Error {
                generation_id,
                error: err,
            });
        }
    }

    let _ = active.compare_exchange(generation_id, 0, Ordering::SeqCst, Ordering::SeqCst);
}

fn worker_loop(
    job_rx: mpsc::Receiver<Job>,
    mut backend: Box<dyn InferenceBackend>,
    config: Arc<RwLock<AiConfig>>,
    events: broadcast::Sender<InferenceEvent>,
    active: Arc<AtomicU64>,
) {
    let mut cache = InferenceCache::new(64);
    let mut pending: Option<PreparedJob> = None;

    loop {
        let first_job = match pending.take() {
            Some(job) => job,
            None => {
                let raw = match job_rx.recv() {
                    Ok(job) => job,
                    Err(_) => break,
                };
                match prepare_job(raw, &config, &events, &active, &mut cache) {
                    JobResolution::Handled => continue,
                    JobResolution::NeedsInference(job) => {
                        let _ = events.send(InferenceEvent::Started {
                            generation_id: job.generation_id,
                        });
                        job
                    }
                }
            }
        };

        let session_sig = first_job.model_sig.clone();
        let session_cfg = config.read().clone();
        let mut current: Option<PreparedJob> = Some(first_job);
        let mut shutdown = false;

        let res = backend.run_session(&session_cfg, &mut |session| {
            if let Some(job) = current.take() {
                execute_prepared(session, job, &events, &active, &mut cache);
                return SessionAction::Continue;
            }

            let keep_alive = config.read().keep_alive_ms;
            let next_raw = match keep_alive {
                Some(ms) if ms > 0 => match job_rx.recv_timeout(Duration::from_millis(ms)) {
                    Ok(job) => job,
                    Err(RecvTimeoutError::Timeout) => {
                        info!("keep-alive écoulé — décharge du modèle");
                        return SessionAction::ReloadOrUnload;
                    }
                    Err(RecvTimeoutError::Disconnected) => {
                        shutdown = true;
                        return SessionAction::ReloadOrUnload;
                    }
                },
                _ => match job_rx.recv() {
                    Ok(job) => job,
                    Err(_) => {
                        shutdown = true;
                        return SessionAction::ReloadOrUnload;
                    }
                },
            };

            match prepare_job(next_raw, &config, &events, &active, &mut cache) {
                JobResolution::Handled => SessionAction::Continue,
                JobResolution::NeedsInference(next_job) => {
                    let _ = events.send(InferenceEvent::Started {
                        generation_id: next_job.generation_id,
                    });
                    if next_job.model_sig != session_sig {
                        pending = Some(next_job);
                        return SessionAction::ReloadOrUnload;
                    }
                    current = Some(next_job);
                    SessionAction::Continue
                }
            }
        });

        if let Err(err) = res {
            warn!(?err, "session modèle échouée");
            if let Some(failed) = current.take() {
                let _ = events.send(InferenceEvent::Error {
                    generation_id: failed.generation_id,
                    error: err,
                });
                let _ = active.compare_exchange(
                    failed.generation_id,
                    0,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                );
            }
        }

        if shutdown {
            break;
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::thread;

    struct FakeBackend {
        delay_ms: u64,
        calls: Arc<AtomicUsize>,
    }

    impl FakeBackend {
        fn new(delay_ms: u64) -> Self {
            Self {
                delay_ms,
                calls: Arc::new(AtomicUsize::new(0)),
            }
        }
    }

    impl InferenceBackend for FakeBackend {
        fn ensure_loaded(&mut self, _config: &AiConfig) -> Result<(), RunaError> {
            Ok(())
        }

        fn unload(&mut self) {}

        fn generate(
            &mut self,
            params: GenerateParams<'_>,
            on_token: &mut dyn FnMut(&str),
        ) -> Result<GenerateOutcome, RunaError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            for token in ["t1", "t2", "t3"] {
                if params.active_id.load(Ordering::SeqCst) != params.generation_id {
                    return Ok(GenerateOutcome::Cancelled);
                }
                thread::sleep(Duration::from_millis(self.delay_ms));
                if params.active_id.load(Ordering::SeqCst) != params.generation_id {
                    return Ok(GenerateOutcome::Cancelled);
                }
                on_token(token);
            }
            Ok(GenerateOutcome::Completed {
                text: "Bonjour !".into(),
                metrics: InferenceMetrics {
                    duration_ms: 10,
                    ttft_ms: 3,
                    tokens_generated: 3,
                    tokens_per_sec: 300.0,
                    using_gpu: false,
                    from_cache: false,
                },
            })
        }
    }

    #[test]
    fn cancel_stops_before_third_token() {
        let config = Arc::new(RwLock::new(AiConfig {
            n_ctx: 512,
            n_gpu_layers: 0,
            max_tokens: 32,
            ..AiConfig::default()
        }));
        let worker = LlmWorker::spawn(Box::new(FakeBackend::new(40)), Arc::clone(&config));
        let mut rx = worker.subscribe();

        worker
            .enqueue(Job::Correct(CorrectRequest {
                text: "hi".into(),
                tone: shared_types::Tone::Fluid,
                context: shared_types::WritingContext::Note,
                custom_tone_id: None,
                generation_id: 7,
            }))
            .expect("enqueue");

        let mut saw_token = false;
        for _ in 0..20 {
            match rx.try_recv() {
                Ok(InferenceEvent::Token { .. }) => {
                    saw_token = true;
                    break;
                }
                Ok(_) => {}
                Err(_) => thread::sleep(Duration::from_millis(5)),
            }
        }
        assert!(saw_token, "attendu au moins un token");

        worker.cancel_current().expect("cancel");

        let mut cancelled = false;
        let mut third = false;
        let deadline = std::time::Instant::now() + Duration::from_millis(500);
        while std::time::Instant::now() < deadline {
            match rx.try_recv() {
                Ok(InferenceEvent::Cancelled { generation_id }) => {
                    assert_eq!(generation_id, 7);
                    cancelled = true;
                    break;
                }
                Ok(InferenceEvent::Token { text, .. }) if text == "t2" => {
                    third = true;
                }
                Ok(InferenceEvent::Done { .. }) => {
                    panic!("Done inattendu après cancel");
                }
                _ => thread::sleep(Duration::from_millis(5)),
            }
        }
        assert!(cancelled, "Cancelled attendu");
        assert!(!third, "le 3e token ne doit pas être émis");
    }

    #[test]
    fn cancel_before_started_emits_cancelled() {
        let config = Arc::new(RwLock::new(AiConfig {
            n_ctx: 512,
            n_gpu_layers: 0,
            max_tokens: 32,
            ..AiConfig::default()
        }));
        let worker = LlmWorker::spawn(Box::new(FakeBackend::new(200)), Arc::clone(&config));
        let mut rx = worker.subscribe();

        worker
            .enqueue(Job::Correct(CorrectRequest {
                text: "hi".into(),
                tone: shared_types::Tone::Fluid,
                context: shared_types::WritingContext::Note,
                custom_tone_id: None,
                generation_id: 42,
            }))
            .expect("enqueue");
        worker.cancel_current().expect("cancel");

        let mut cancelled = false;
        let mut saw_token = false;
        let deadline = std::time::Instant::now() + Duration::from_millis(500);
        while std::time::Instant::now() < deadline {
            match rx.try_recv() {
                Ok(InferenceEvent::Cancelled { generation_id }) => {
                    assert!(generation_id == 42 || generation_id == 0);
                    cancelled = true;
                    break;
                }
                Ok(InferenceEvent::Token { .. }) => {
                    saw_token = true;
                }
                Ok(InferenceEvent::Done { .. }) => {
                    panic!("Done inattendu");
                }
                _ => thread::sleep(Duration::from_millis(5)),
            }
        }
        assert!(cancelled, "Cancelled attendu");
        assert!(!saw_token, "aucun token avant Started/cancel");
    }

    #[test]
    fn unsupported_backend_emits_error_event() {
        let config = Arc::new(RwLock::new(AiConfig {
            n_ctx: 512,
            n_gpu_layers: 0,
            max_tokens: 32,
            ..AiConfig::default()
        }));
        let worker = LlmWorker::spawn(Box::new(UnsupportedBackend), Arc::clone(&config));
        let mut rx = worker.subscribe();

        worker
            .enqueue(Job::Correct(CorrectRequest {
                text: "hi".into(),
                tone: shared_types::Tone::Fluid,
                context: shared_types::WritingContext::Note,
                custom_tone_id: None,
                generation_id: 9,
            }))
            .expect("enqueue");

        let mut saw_error = false;
        let deadline = std::time::Instant::now() + Duration::from_millis(500);
        while std::time::Instant::now() < deadline {
            match rx.try_recv() {
                Ok(InferenceEvent::Error {
                    generation_id,
                    error,
                }) => {
                    assert_eq!(generation_id, 9);
                    assert!(matches!(error, RunaError::Unsupported { .. }));
                    saw_error = true;
                    break;
                }
                Ok(InferenceEvent::Done { .. }) => panic!("Done inattendu"),
                _ => thread::sleep(Duration::from_millis(5)),
            }
        }
        assert!(saw_error, "Error Unsupported attendu");
    }

    #[test]
    fn cache_hits_on_identical_request_and_applies_typography() {
        let config = Arc::new(RwLock::new(AiConfig {
            french_typography: true,
            ..AiConfig::default()
        }));
        let backend = FakeBackend::new(0);
        let calls = Arc::clone(&backend.calls);
        let worker = LlmWorker::spawn(Box::new(backend), Arc::clone(&config));
        let mut rx = worker.subscribe();

        for gen_id in [1_u64, 2_u64] {
            worker
                .enqueue(Job::Correct(CorrectRequest {
                    text: "bonjour !".into(),
                    tone: Tone::Faithful,
                    context: WritingContext::Note,
                    custom_tone_id: None,
                    generation_id: gen_id,
                }))
                .expect("enqueue");

            let deadline = std::time::Instant::now() + Duration::from_millis(500);
            let mut got_done = None;
            while std::time::Instant::now() < deadline {
                if let Ok(InferenceEvent::Done {
                    generation_id,
                    full_text,
                    metrics,
                }) = rx.try_recv()
                    && generation_id == gen_id
                {
                    got_done = Some((full_text, metrics));
                    break;
                }
                thread::sleep(Duration::from_millis(5));
            }
            let (text, metrics) = got_done.expect("done event");
            assert_eq!(text, "Bonjour\u{202F}!");
            let m = metrics.expect("metrics");
            if gen_id == 1 {
                assert!(!m.from_cache);
            } else {
                assert!(m.from_cache);
            }
        }

        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn faithful_shares_cache_across_writing_contexts() {
        let config = Arc::new(RwLock::new(AiConfig::default()));
        let backend = FakeBackend::new(0);
        let calls = Arc::clone(&backend.calls);
        let worker = LlmWorker::spawn(Box::new(backend), Arc::clone(&config));
        let mut rx = worker.subscribe();

        for (gen_id, ctx) in [
            (10_u64, WritingContext::Mail),
            (11_u64, WritingContext::General),
        ] {
            worker
                .enqueue(Job::Correct(CorrectRequest {
                    text: "salut".into(),
                    tone: Tone::Faithful,
                    context: ctx,
                    custom_tone_id: None,
                    generation_id: gen_id,
                }))
                .expect("enqueue");

            let deadline = std::time::Instant::now() + Duration::from_millis(500);
            let mut got_done = None;
            while std::time::Instant::now() < deadline {
                if let Ok(InferenceEvent::Done {
                    generation_id,
                    metrics,
                    ..
                }) = rx.try_recv()
                    && generation_id == gen_id
                {
                    got_done = Some(metrics);
                    break;
                }
                thread::sleep(Duration::from_millis(5));
            }
            let m = got_done.expect("done event").expect("metrics");
            if gen_id == 10 {
                assert!(!m.from_cache);
            } else {
                assert!(m.from_cache);
            }
        }

        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
