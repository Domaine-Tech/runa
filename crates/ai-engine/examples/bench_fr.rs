//! Benchmark FR local pour comparer modèles GGUF, GPU/CPU et Prompt Lookup.
//! Usage :
//!   cargo run --release -p ai-engine --features llama-vulkan --example bench_fr -- --model <chemin.gguf>

#[cfg(not(feature = "llama"))]
fn main() {
    eprintln!(
        "Compilez avec --features llama (ou llama-vulkan) : cargo run --release -p ai-engine --features llama --example bench_fr -- --model <chemin.gguf>"
    );
}

#[cfg(feature = "llama")]
fn main() {
    if let Err(err) = run_bench() {
        eprintln!("Erreur benchmark: {err}");
        std::process::exit(1);
    }
}

#[cfg(feature = "llama")]
fn run_bench() -> Result<(), Box<dyn std::error::Error>> {
    use std::sync::atomic::AtomicU64;
    use std::time::Instant;

    use ai_engine::llama::LlamaBackend;
    use ai_engine::prompts::{correction_prompt, translation_prompt};
    use ai_engine::worker::{
        GenerateOutcome, GenerateParams, InferenceBackend, SessionAction,
    };
    use shared_types::{AiConfig, Language, Tone, WritingContext};
    use shared_utils::trim_model_output;

    let mut args = std::env::args().skip(1);
    let mut model_path = None;
    let mut gpu_layers = -1_i32;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--model" => model_path = args.next(),
            "--gpu-layers" => {
                if let Some(v) = args.next() {
                    gpu_layers = v.parse()?;
                }
            }
            _ => {}
        }
    }

    let model_path = match model_path {
        Some(p) => p,
        None => shared_utils::default_model_path()?.display().to_string(),
    };

    let config = AiConfig {
        model_path: model_path.clone(),
        n_gpu_layers: gpu_layers,
        ..AiConfig::default()
    };

    struct Case {
        category: &'static str,
        tone: Tone,
        context: WritingContext,
        input: &'static str,
        expected: &'static str,
        is_translate: bool,
    }

    let cases: &[Case] = &[
        Case {
            category: "phonétique",
            tone: Tone::Faithful,
            context: WritingContext::General,
            input: "il es land et es pas toujour corecte sur l'ortograph rensegne toit",
            expected: "il est lent et n'est pas toujours correct sur l'orthographe renseigne-toi",
            is_translate: false,
        },
        Case {
            category: "phonétique",
            tone: Tone::Faithful,
            context: WritingContext::General,
            input: "en gros je veux amelioer ce systeme pour qu'il sopit meilleur plus pertant",
            expected: "en gros je veux améliorer ce système pour qu'il soit meilleur plus pertinent",
            is_translate: false,
        },
        Case {
            category: "homophones",
            tone: Tone::Faithful,
            context: WritingContext::General,
            input: "Je tes dit qu'ils son déjà parti mais sa va comme même.",
            expected: "Je t'ai dit qu'ils sont déjà partis mais ça va quand même.",
            is_translate: false,
        },
        Case {
            category: "accords",
            tone: Tone::Faithful,
            context: WritingContext::General,
            input: "Les rapport que j'ai rédiger hier sont déjà envoyer a la direction.",
            expected: "Les rapports que j'ai rédigés hier sont déjà envoyés à la direction.",
            is_translate: false,
        },
        Case {
            category: "élisions",
            tone: Tone::Faithful,
            context: WritingContext::General,
            input: "Je pense que'il es d accord avec ce qu il a proposer.",
            expected: "Je pense qu'il est d'accord avec ce qu'il a proposé.",
            is_translate: false,
        },
        Case {
            category: "déjà_propre",
            tone: Tone::Faithful,
            context: WritingContext::General,
            input: "Bonjour, peux-tu vérifier https://runa.app avant la réunion de 14h30 ?",
            expected: "Bonjour, peux-tu vérifier https://runa.app avant la réunion de 14h30 ?",
            is_translate: false,
        },
        Case {
            category: "non_interaction",
            tone: Tone::Faithful,
            context: WritingContext::General,
            input: "Salut ! Tu peux m'aider a corriger se texte ?",
            expected: "Salut ! Tu peux m'aider à corriger ce texte ?",
            is_translate: false,
        },
        Case {
            category: "régression_nég_fidèle",
            tone: Tone::Faithful,
            context: WritingContext::Note,
            input: "j ne comprnt pa ce que tu me di",
            expected: "Je ne comprends pas ce que tu me dis.",
            is_translate: false,
        },
        Case {
            category: "régression_nég_concis",
            tone: Tone::Concise,
            context: WritingContext::Note,
            input: "j ne comprnt pa ce que tu me di",
            expected: "Je ne comprends pas ce que tu me dis.",
            is_translate: false,
        },
        Case {
            category: "ton_fluide",
            tone: Tone::Fluid,
            context: WritingContext::General,
            input: "j ne comprnt pa ce que tu me di, tu peut reexpliquer ?",
            expected: "Je ne comprends pas ce que tu me dis, tu peux réexpliquer ?",
            is_translate: false,
        },
        Case {
            category: "ton_formel",
            tone: Tone::Formal,
            context: WritingContext::Mail,
            input: "j ne comprnt pa ce que tu me di",
            expected: "Je ne comprends pas ce que vous me dites.",
            is_translate: false,
        },
        Case {
            category: "ton_amical",
            tone: Tone::Friendly,
            context: WritingContext::Chat,
            input: "j ne comprnt pa ce que tu me di",
            expected: "Je n'ai pas bien compris ce que tu me dis.",
            is_translate: false,
        },
        Case {
            category: "traduction_fr_en",
            tone: Tone::Faithful,
            context: WritingContext::General,
            input: "Peux-tu me confirmer si la mise à jour est prête pour demain matin ?",
            expected: "Can you confirm if the update is ready for tomorrow morning?",
            is_translate: true,
        },
    ];

    let mut backend = LlamaBackend::try_new()?;
    println!("Modèle : {model_path}");
    println!("GPU offload disponible : {}", backend.supports_gpu_offload());

    let active_id = AtomicU64::new(1);
    let mut idx = 0_usize;
    let mut total_ttft = 0_u64;
    let mut total_ms = 0_u64;
    let mut total_tokens = 0_u32;

    let session_start = Instant::now();
    backend.run_session(&config, &mut |session| {
        if idx >= cases.len() {
            return SessionAction::ReloadOrUnload;
        }
        let c = &cases[idx];
        let gen_id = (idx + 1) as u64;
        active_id.store(gen_id, std::sync::atomic::Ordering::SeqCst);

        let bundle = if c.is_translate {
            translation_prompt(Language::Fr, Language::En, c.input)
        } else {
            correction_prompt(c.tone, c.context, None, c.input)
        };

        let is_faithful = !c.is_translate && c.tone == Tone::Faithful;
        let is_concise = !c.is_translate && c.tone == Tone::Concise;
        let temperature = if c.is_translate {
            0.2
        } else if is_faithful {
            0.0
        } else if is_concise {
            0.12
        } else {
            0.15
        };

        let params = GenerateParams {
            prompt: &bundle,
            temperature,
            max_tokens: 512,
            generation_id: gen_id,
            active_id: &active_id,
            speculative_lookup: is_faithful,
            is_faithful,
            is_concise,
        };

        match session.generate(params, &mut |_| {}) {
            Ok(GenerateOutcome::Completed { text, metrics }) => {
                let cleaned = trim_model_output(&text);
                total_ttft += metrics.ttft_ms;
                total_ms += metrics.duration_ms;
                total_tokens += metrics.tokens_generated;
                println!(
                    "[{}] ttft={}ms dur={}ms {:.1} tok/s gpu={}\n  IN : {}\n  OUT: {}\n  REF: {}",
                    c.category,
                    metrics.ttft_ms,
                    metrics.duration_ms,
                    metrics.tokens_per_sec,
                    metrics.using_gpu,
                    c.input,
                    cleaned,
                    c.expected,
                );
            }
            Ok(GenerateOutcome::Cancelled) => println!("[{}] Annulé", c.category),
            Err(err) => println!("[{}] Erreur: {err}", c.category),
        }

        idx += 1;
        SessionAction::Continue
    })?;

    let n = cases.len() as u64;
    println!(
        "\nRésumé ({n} cas, total {} ms dont chargement) : TTFT moyen = {} ms | Débit moyen = {:.1} tok/s",
        session_start.elapsed().as_millis(),
        total_ttft / n.max(1),
        (total_tokens as f32) / ((total_ms as f32 / 1000.0).max(0.001))
    );
    Ok(())
}
