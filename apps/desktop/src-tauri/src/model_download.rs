//! Téléchargement explicite du GGUF par profil (thread dédié, hors llm-worker).

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};
use shared_types::{ModelDownloadEvent, ModelProfileId, RunaError};
use shared_utils::{
    DEFAULT_MODEL_BLAKE3, blake3_file, catalog_entry, model_path_for, models_dir, sha256_file,
};
use tokio::sync::broadcast;
use tracing::{info, warn};

static DOWNLOAD_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

pub struct ModelDownloadHub {
    events: broadcast::Sender<ModelDownloadEvent>,
}

impl ModelDownloadHub {
    pub fn new() -> Self {
        let (events, _) = broadcast::channel(16);
        Self { events }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ModelDownloadEvent> {
        self.events.subscribe()
    }

    pub fn start_profile(&self, profile: ModelProfileId) -> Result<(), RunaError> {
        if DOWNLOAD_IN_FLIGHT
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(RunaError::InvalidInput {
                message: "téléchargement déjà en cours".into(),
            });
        }

        let dest = match model_path_for(profile) {
            Ok(p) => p,
            Err(err) => {
                DOWNLOAD_IN_FLIGHT.store(false, Ordering::SeqCst);
                return Err(err);
            }
        };
        let events = self.events.clone();

        if let Err(err) = std::thread::Builder::new()
            .name("model-download".into())
            .spawn(move || {
                let result = download_model_file(profile, &dest, &events);
                if let Err(err) = result {
                    warn!(?err, ?profile, "téléchargement modèle échoué");
                    let _ = events.send(ModelDownloadEvent::Error {
                        error: err,
                        profile_id: Some(profile),
                    });
                }
                DOWNLOAD_IN_FLIGHT.store(false, Ordering::SeqCst);
            })
        {
            DOWNLOAD_IN_FLIGHT.store(false, Ordering::SeqCst);
            return Err(RunaError::Internal {
                message: format!("spawn model-download: {err}"),
            });
        }

        Ok(())
    }
}

fn verify_existing_file(profile: ModelProfileId, dest: &Path) -> Result<bool, RunaError> {
    if !dest.is_file() {
        return Ok(false);
    }
    if profile == ModelProfileId::Legacy {
        let hash = blake3_file(dest)?;
        return Ok(hash == DEFAULT_MODEL_BLAKE3);
    }
    let expected = catalog_entry(profile).sha256;
    let hash = sha256_file(dest)?;
    Ok(hash == expected)
}

fn download_model_file(
    profile: ModelProfileId,
    dest: &Path,
    events: &broadcast::Sender<ModelDownloadEvent>,
) -> Result<(), RunaError> {
    let entry = catalog_entry(profile);

    if verify_existing_file(profile, dest)? {
        info!(path = %dest.display(), ?profile, "modèle déjà présent (hash OK)");
        let _ = events.send(ModelDownloadEvent::Done {
            path: dest.display().to_string(),
            profile_id: Some(profile),
        });
        return Ok(());
    }

    if dest.is_file() {
        warn!(
            path = %dest.display(),
            ?profile,
            "fichier présent mais hash inattendu — retéléchargement"
        );
    }

    let dir = models_dir()?;
    fs::create_dir_all(&dir).map_err(|e| RunaError::Internal {
        message: format!("mkdir models: {e}"),
    })?;

    let partial = partial_path(dest);
    if partial.exists() {
        let _ = fs::remove_file(&partial);
    }

    // Timeout global du GET (modèle 2,5–5,2 Go) — évite un hang infini.
    const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60 * 60);

    let client = reqwest::blocking::Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .build()
        .map_err(|e| RunaError::Internal {
            message: format!("client http: {e}"),
        })?;

    let mut response = client.get(entry.url).send().map_err(|e| {
        if e.is_timeout() {
            RunaError::ModelUnavailable {
                message: format!(
                    "téléchargement modèle interrompu (timeout {} min)",
                    DOWNLOAD_TIMEOUT.as_secs() / 60
                ),
            }
        } else {
            RunaError::Internal {
                message: format!("GET modèle: {e}"),
            }
        }
    })?;

    if !response.status().is_success() {
        return Err(RunaError::Internal {
            message: format!("HTTP {} pour le modèle {}", response.status(), entry.name),
        });
    }

    let total = response.content_length().or(Some(entry.size_bytes));
    let _ = events.send(ModelDownloadEvent::Started {
        total_bytes: total,
        profile_id: Some(profile),
    });

    let mut file = File::create(&partial).map_err(|e| RunaError::Internal {
        message: format!("création {}: {e}", partial.display()),
    })?;

    let mut sha256 = Sha256::new();
    let mut blake = blake3::Hasher::new();
    let mut buf = [0_u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_emit = 0_u64;

    loop {
        let n = response.read(&mut buf).map_err(|e| RunaError::Internal {
            message: format!("lecture flux: {e}"),
        })?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| RunaError::Internal {
            message: format!("écriture partial: {e}"),
        })?;
        if profile == ModelProfileId::Legacy {
            blake.update(&buf[..n]);
        } else {
            sha256.update(&buf[..n]);
        }
        downloaded += n as u64;

        if downloaded.saturating_sub(last_emit) >= 512 * 1024 || Some(downloaded) == total {
            let _ = events.send(ModelDownloadEvent::Progress {
                downloaded_bytes: downloaded,
                total_bytes: total,
                profile_id: Some(profile),
            });
            last_emit = downloaded;
        }
    }

    file.flush().map_err(|e| RunaError::Internal {
        message: format!("flush partial: {e}"),
    })?;
    drop(file);

    if profile == ModelProfileId::Legacy {
        let hash = blake.finalize().to_hex().to_string();
        if hash != DEFAULT_MODEL_BLAKE3 {
            let _ = fs::remove_file(&partial);
            return Err(RunaError::ModelUnavailable {
                message: format!(
                    "hash blake3 invalide (obtenu {hash}, attendu {DEFAULT_MODEL_BLAKE3})"
                ),
            });
        }
    } else {
        let digest = sha256.finalize();
        let mut hash = String::with_capacity(64);
        for b in digest {
            let _ = write!(hash, "{b:02x}");
        }
        if hash != entry.sha256 {
            let _ = fs::remove_file(&partial);
            return Err(RunaError::ModelUnavailable {
                message: format!(
                    "hash sha256 invalide (obtenu {hash}, attendu {})",
                    entry.sha256
                ),
            });
        }
    }

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&partial, dest).map_err(|e| RunaError::Internal {
        message: format!("rename modèle: {e}"),
    })?;

    info!(path = %dest.display(), ?profile, "modèle téléchargé et vérifié (SHA-256)");
    let _ = events.send(ModelDownloadEvent::Done {
        path: dest.display().to_string(),
        profile_id: Some(profile),
    });
    Ok(())
}

fn partial_path(dest: &Path) -> PathBuf {
    let mut p = dest.as_os_str().to_os_string();
    p.push(".partial");
    PathBuf::from(p)
}
