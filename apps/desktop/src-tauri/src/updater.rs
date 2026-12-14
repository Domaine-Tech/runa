//! Auto-update (S5+) — endpoint GitHub Releases / latest.json uniquement.
//! Aucun texte utilisateur / presse-papiers n’est envoyé.
//! Jamais d’install / restart sans action utilisateur ; arrêt propre du trigger avant restart.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::RwLock as SyncRwLock;
use shared_types::{RunaError, UpdateStatus};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;
use tokio::sync::broadcast;
use tracing::{info, warn};

use crate::show_main_window;
use crate::state::AppState;

pub const RELEASE_PAGE_URL: &str = "https://github.com/Domaine-Tech/runa/releases/latest";
const RELEASE_TAG_BASE_URL: &str = "https://github.com/Domaine-Tech/runa/releases/tag";
const STARTUP_DELAY_SECS: u64 = 5;
const CHECK_TIMEOUT_SECS: u64 = 15;
const PROGRESS_THROTTLE_MS: u64 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
enum LinuxPackageKind {
    Rpm,
    Deb,
    Generic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
enum LinuxInstallStrategy {
    AppImage,
    PkexecPackage(LinuxPackageKind),
    ManualOnly(LinuxPackageKind),
}

fn release_url_for_version(version: &str) -> String {
    let trimmed = version.trim().trim_start_matches('v');
    if trimmed.is_empty() {
        RELEASE_PAGE_URL.to_string()
    } else {
        format!("{RELEASE_TAG_BASE_URL}/v{trimmed}")
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn sanitize_version_for_filename(version: &str) -> String {
    let clean: String = version
        .trim()
        .trim_start_matches('v')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if clean.is_empty() {
        "latest".into()
    } else {
        clean
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn linux_updater_target_for(arch: &str, kind: LinuxPackageKind) -> Option<String> {
    let suffix = match kind {
        LinuxPackageKind::Rpm => "rpm",
        LinuxPackageKind::Deb => "deb",
        LinuxPackageKind::Generic => return None,
    };
    Some(format!("linux-{arch}-{suffix}"))
}

#[cfg(target_os = "linux")]
fn has_pkexec() -> bool {
    std::path::Path::new("/usr/bin/pkexec").exists()
        || std::path::Path::new("/bin/pkexec").exists()
}

#[cfg(target_os = "linux")]
fn detect_linux_package_kind() -> LinuxPackageKind {
    use std::path::Path;
    if Path::new("/etc/fedora-release").exists()
        || Path::new("/etc/redhat-release").exists()
        || Path::new("/usr/bin/dnf").exists()
    {
        LinuxPackageKind::Rpm
    } else if Path::new("/usr/bin/dpkg").exists() || Path::new("/usr/bin/apt").exists() {
        LinuxPackageKind::Deb
    } else {
        LinuxPackageKind::Generic
    }
}

#[cfg(target_os = "linux")]
fn detect_linux_install_strategy() -> LinuxInstallStrategy {
    if std::env::var_os("APPIMAGE").is_some() {
        return LinuxInstallStrategy::AppImage;
    }
    let kind = detect_linux_package_kind();
    if matches!(kind, LinuxPackageKind::Rpm | LinuxPackageKind::Deb) && has_pkexec() {
        LinuxInstallStrategy::PkexecPackage(kind)
    } else {
        LinuxInstallStrategy::ManualOnly(kind)
    }
}

#[cfg(target_os = "linux")]
fn is_auto_install_supported() -> bool {
    !matches!(
        detect_linux_install_strategy(),
        LinuxInstallStrategy::ManualOnly(_)
    )
}

#[cfg(not(target_os = "linux"))]
fn is_auto_install_supported() -> bool {
    true
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn linux_manual_install_hint_for(kind: LinuxPackageKind, version: &str) -> String {
    let ver = version.trim().trim_start_matches('v');
    match kind {
        LinuxPackageKind::Rpm => format!(
            "Installation système Linux (RPM) sans pkexec : téléchargez le paquet .rpm v{ver} depuis GitHub Releases puis lancez `sudo dnf upgrade ./Runa-*.rpm`."
        ),
        LinuxPackageKind::Deb => format!(
            "Installation système Linux (DEB) sans pkexec : téléchargez le paquet .deb v{ver} depuis GitHub Releases puis lancez `sudo apt install ./Runa_*.deb`."
        ),
        LinuxPackageKind::Generic => format!(
            "Installation système Linux hors AppImage : téléchargez la v{ver} depuis GitHub Releases (ou utilisez l’AppImage pour les MAJ automatiques en 1 clic)."
        ),
    }
}

fn update_install_capabilities(version: &str) -> (bool, Option<String>) {
    if is_auto_install_supported() {
        (true, None)
    } else {
        #[cfg(target_os = "linux")]
        {
            let kind = detect_linux_package_kind();
            (false, Some(linux_manual_install_hint_for(kind, version)))
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = version;
            (true, None)
        }
    }
}

fn build_updater(app: &AppHandle) -> Result<tauri_plugin_updater::Updater, String> {
    #[cfg(target_os = "linux")]
    {
        if let LinuxInstallStrategy::PkexecPackage(kind) = detect_linux_install_strategy()
            && let Some(target) = linux_updater_target_for(std::env::consts::ARCH, kind)
        {
            return app
                .updater_builder()
                .target(target)
                .build()
                .map_err(|e| e.to_string());
        }
    }
    app.updater().map_err(|e| e.to_string())
}

#[cfg(target_os = "linux")]
fn install_linux_package_via_pkexec(
    kind: LinuxPackageKind,
    version: &str,
    bytes: &[u8],
) -> Result<(), String> {
    use std::path::Path;
    use std::process::Command;

    let ext = match kind {
        LinuxPackageKind::Rpm => "rpm",
        LinuxPackageKind::Deb => "deb",
        LinuxPackageKind::Generic => {
            return Err("format de paquet Linux non pris en charge".into());
        }
    };
    let safe_ver = sanitize_version_for_filename(version);
    let pid = std::process::id();
    let pkg_path = std::env::temp_dir().join(format!("runa-update-{safe_ver}-{pid}.{ext}"));

    std::fs::write(&pkg_path, bytes)
        .map_err(|e| format!("écriture du paquet temporaire échouée : {e}"))?;

    let path_str = pkg_path.to_string_lossy().into_owned();
    let args: Vec<&str> = match kind {
        LinuxPackageKind::Rpm => {
            if Path::new("/usr/bin/dnf").exists() {
                vec!["dnf", "upgrade", "-y", &path_str]
            } else {
                vec!["rpm", "-Uvh", &path_str]
            }
        }
        LinuxPackageKind::Deb => {
            if Path::new("/usr/bin/apt-get").exists() {
                vec!["apt-get", "install", "-y", &path_str]
            } else {
                vec!["dpkg", "-i", &path_str]
            }
        }
        LinuxPackageKind::Generic => unreachable!(),
    };

    let output = Command::new("pkexec").args(&args).output();
    let _ = std::fs::remove_file(&pkg_path);

    let output = output.map_err(|e| format!("lancement pkexec échoué : {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let code = output.status.code().unwrap_or(-1);
    if code == 126 || code == 127 {
        return Err("authentification système annulée".into());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if stderr.is_empty() {
        Err(format!("installation paquet échouée (code {code})"))
    } else {
        Err(format!("installation paquet échouée : {stderr}"))
    }
}

/// État centralisé + diffuseur d'événements pour le système de mise à jour.
#[derive(Clone)]
pub struct UpdaterHub {
    busy: Arc<AtomicBool>,
    status: Arc<SyncRwLock<UpdateStatus>>,
    tx: broadcast::Sender<UpdateStatus>,
}

impl Default for UpdaterHub {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdaterHub {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(32);
        Self {
            busy: Arc::new(AtomicBool::new(false)),
            status: Arc::new(SyncRwLock::new(UpdateStatus::Idle)),
            tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<UpdateStatus> {
        self.tx.subscribe()
    }

    pub fn current_status(&self) -> UpdateStatus {
        self.status.read().clone()
    }

    pub fn set_status(&self, next: UpdateStatus) {
        *self.status.write() = next.clone();
        let _ = self.tx.send(next);
    }

    pub fn try_acquire_busy(&self) -> Option<BusyGuard> {
        if self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            Some(BusyGuard {
                flag: Arc::clone(&self.busy),
            })
        } else {
            None
        }
    }
}

pub struct BusyGuard {
    flag: Arc<AtomicBool>,
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

/// Check non-bloquant au démarrage : attend 5 s puis publie `Available` dans l'UI (zéro modal).
pub fn spawn_startup_check(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(STARTUP_DELAY_SECS)).await;
        match check_for_update_inner(&app, false).await {
            Ok(UpdateStatus::Available { version, .. }) => {
                info!(%version, "mise à jour disponible (startup check)");
            }
            Ok(_) => {
                info!("pas de mise à jour (startup check)");
            }
            Err(err) => {
                warn!(error = %err, "check MAJ au démarrage échoué — app continue");
            }
        }
    });
}

/// Tray : vérifie en arrière-plan et ouvre la fenêtre principale si MAJ dispo (ou dialogue si cachée).
pub fn spawn_tray_check(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let main_visible = app
            .get_webview_window("main")
            .and_then(|w| w.is_visible().ok())
            .unwrap_or(false);

        match check_for_update_inner(&app, true).await {
            Ok(UpdateStatus::Available { .. }) => {
                show_main_window(&app);
            }
            Ok(UpdateStatus::UpToDate { current_version }) => {
                if !main_visible {
                    let app_dlg = app.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        let _ = app_dlg
                            .dialog()
                            .message(format!("Runa v{current_version} est déjà à jour."))
                            .title("Mise à jour")
                            .kind(MessageDialogKind::Info)
                            .blocking_show();
                    })
                    .await;
                }
            }
            Ok(_) => {}
            Err(err) => {
                warn!(error = %err, "vérification MAJ tray échouée");
                if !main_visible {
                    let app_dlg = app.clone();
                    let msg = format!(
                        "Impossible de vérifier la mise à jour.\n{err}\n\nVous pouvez consulter {RELEASE_PAGE_URL}"
                    );
                    let _ = tokio::task::spawn_blocking(move || {
                        let _ = app_dlg
                            .dialog()
                            .message(msg)
                            .title("Mise à jour")
                            .kind(MessageDialogKind::Error)
                            .blocking_show();
                    })
                    .await;
                }
            }
        }
    });
}

pub async fn check_for_update_inner(
    app: &AppHandle,
    surface_errors: bool,
) -> Result<UpdateStatus, RunaError> {
    let hub = app
        .try_state::<AppState>()
        .map(|s| s.updater.clone())
        .ok_or_else(|| RunaError::Internal {
            message: "AppState indisponible".into(),
        })?;

    let Some(_guard) = hub.try_acquire_busy() else {
        return Ok(hub.current_status());
    };

    hub.set_status(UpdateStatus::Checking);
    let current_version = app.package_info().version.to_string();

    if !is_auto_install_supported() {
        let (target_ver, release_url, hint) = match hub.current_status() {
            UpdateStatus::Available {
                version,
                release_url,
                manual_install_hint,
                ..
            } => (
                version.clone(),
                release_url,
                manual_install_hint.unwrap_or_else(|| {
                    linux_manual_install_hint_for(LinuxPackageKind::Generic, &version)
                }),
            ),
            _ => (
                current_version.clone(),
                RELEASE_PAGE_URL.into(),
                linux_manual_install_hint_for(LinuxPackageKind::Generic, &current_version),
            ),
        };
        warn!(version = %target_ver, "auto-installation refusée hors AppImage sur Linux");
        hub.set_status(UpdateStatus::Error {
            message: hint.clone(),
            release_url,
        });
        return Err(RunaError::unsupported(hint));
    }

    let updater = match build_updater(app) {
        Ok(u) => u,
        Err(err) => {
            let msg = format!("plugin updater indisponible : {err}");
            if surface_errors {
                hub.set_status(UpdateStatus::Error {
                    message: msg.clone(),
                    release_url: RELEASE_PAGE_URL.into(),
                });
            } else {
                hub.set_status(UpdateStatus::Idle);
            }
            return Err(RunaError::Internal { message: msg });
        }
    };

    let check_res = tokio::time::timeout(
        Duration::from_secs(CHECK_TIMEOUT_SECS),
        updater.check(),
    )
    .await;

    match check_res {
        Ok(Ok(Some(update))) => {
            let release_url = release_url_for_version(&update.version);
            let (auto_install_supported, manual_install_hint) =
                update_install_capabilities(&update.version);
            let status = UpdateStatus::Available {
                current_version,
                version: update.version,
                notes: update.body,
                pub_date: update.date.map(|d| d.to_string()),
                release_url,
                auto_install_supported,
                manual_install_hint,
            };
            hub.set_status(status.clone());
            Ok(status)
        }
        Ok(Ok(None)) => {
            let status = UpdateStatus::UpToDate { current_version };
            hub.set_status(status.clone());
            Ok(status)
        }
        Ok(Err(err)) => {
            let msg = format!("vérification impossible : {err}");
            if surface_errors {
                hub.set_status(UpdateStatus::Error {
                    message: msg.clone(),
                    release_url: RELEASE_PAGE_URL.into(),
                });
            } else {
                hub.set_status(UpdateStatus::Idle);
            }
            Err(RunaError::Internal { message: msg })
        }
        Err(_) => {
            let msg = "délai dépassé lors de la vérification des mises à jour".to_string();
            if surface_errors {
                hub.set_status(UpdateStatus::Error {
                    message: msg.clone(),
                    release_url: RELEASE_PAGE_URL.into(),
                });
            } else {
                hub.set_status(UpdateStatus::Idle);
            }
            Err(RunaError::Internal { message: msg })
        }
    }
}

pub async fn install_update_inner(app: &AppHandle) -> Result<(), RunaError> {
    let hub = app
        .try_state::<AppState>()
        .map(|s| s.updater.clone())
        .ok_or_else(|| RunaError::Internal {
            message: "AppState indisponible".into(),
        })?;

    let Some(_guard) = hub.try_acquire_busy() else {
        return Err(RunaError::Internal {
            message: "une opération de mise à jour est déjà en cours".into(),
        });
    };

    let current_version = app.package_info().version.to_string();

    if !is_auto_install_supported() {
        #[cfg(target_os = "linux")]
        let detected_kind = detect_linux_package_kind();
        #[cfg(not(target_os = "linux"))]
        let detected_kind = LinuxPackageKind::Generic;

        let (target_ver, release_url, hint) = match hub.current_status() {
            UpdateStatus::Available {
                version,
                release_url,
                manual_install_hint,
                ..
            } => (
                version.clone(),
                release_url,
                manual_install_hint
                    .unwrap_or_else(|| linux_manual_install_hint_for(detected_kind, &version)),
            ),
            _ => (
                current_version.clone(),
                RELEASE_PAGE_URL.into(),
                linux_manual_install_hint_for(detected_kind, &current_version),
            ),
        };
        warn!(version = %target_ver, "auto-installation refusée (pkexec/AppImage indisponible)");
        hub.set_status(UpdateStatus::Error {
            message: hint.clone(),
            release_url,
        });
        return Err(RunaError::unsupported(hint));
    }

    if inference_busy(app)
        && let Some(state) = app.try_state::<AppState>()
        && let Err(err) = state.ai.cancel().await
    {
        warn!(?err, "annulation inférence avant MAJ échouée");
    }

    let updater = build_updater(app).map_err(|e| {
        let msg = format!("plugin updater indisponible : {e}");
        hub.set_status(UpdateStatus::Error {
            message: msg.clone(),
            release_url: RELEASE_PAGE_URL.into(),
        });
        RunaError::Internal { message: msg }
    })?;

    let check_res = tokio::time::timeout(
        Duration::from_secs(CHECK_TIMEOUT_SECS),
        updater.check(),
    )
    .await;

    let update = match check_res {
        Ok(Ok(Some(u))) => u,
        Ok(Ok(None)) => {
            hub.set_status(UpdateStatus::UpToDate { current_version });
            return Ok(());
        }
        Ok(Err(err)) => {
            let msg = format!("échec récupération mise à jour : {err}");
            hub.set_status(UpdateStatus::Error {
                message: msg.clone(),
                release_url: RELEASE_PAGE_URL.into(),
            });
            return Err(RunaError::Internal { message: msg });
        }
        Err(_) => {
            let msg = "délai dépassé avant téléchargement de la mise à jour".to_string();
            hub.set_status(UpdateStatus::Error {
                message: msg.clone(),
                release_url: RELEASE_PAGE_URL.into(),
            });
            return Err(RunaError::Internal { message: msg });
        }
    };

    let version = update.version.clone();
    info!(%version, "téléchargement mise à jour");
    hub.set_status(UpdateStatus::Downloading {
        version: version.clone(),
        downloaded_bytes: 0,
        total_bytes: None,
    });

    let downloaded = Arc::new(AtomicU64::new(0));
    let last_emit = Arc::new(SyncRwLock::new(
        Instant::now() - Duration::from_millis(PROGRESS_THROTTLE_MS),
    ));
    let hub_chunk = hub.clone();
    let version_chunk = version.clone();
    let hub_finish = hub.clone();
    let version_finish = version.clone();

    let on_chunk = move |chunk_len: usize, content_len: Option<u64>| {
        let total_got =
            downloaded.fetch_add(chunk_len as u64, Ordering::Relaxed) + chunk_len as u64;
        let should_emit = {
            let mut last = last_emit.write();
            if last.elapsed() >= Duration::from_millis(PROGRESS_THROTTLE_MS)
                || content_len.is_some_and(|t| total_got >= t)
            {
                *last = Instant::now();
                true
            } else {
                false
            }
        };
        if should_emit {
            hub_chunk.set_status(UpdateStatus::Downloading {
                version: version_chunk.clone(),
                downloaded_bytes: total_got,
                total_bytes: content_len,
            });
        }
    };
    let on_finish = move || {
        info!("téléchargement MAJ terminé — installation");
        hub_finish.set_status(UpdateStatus::Installing {
            version: version_finish.clone(),
        });
    };

    #[cfg(target_os = "linux")]
    let res: Result<(), String> = match detect_linux_install_strategy() {
        LinuxInstallStrategy::PkexecPackage(kind) => {
            match update.download(on_chunk, on_finish).await {
                Ok(bytes) => {
                    let version_for_pkg = version.clone();
                    tokio::task::spawn_blocking(move || {
                        install_linux_package_via_pkexec(kind, &version_for_pkg, &bytes)
                    })
                    .await
                    .map_err(|e| format!("tâche installation interrompue : {e}"))
                    .and_then(|r| r)
                }
                Err(err) => Err(err.to_string()),
            }
        }
        _ => update
            .download_and_install(on_chunk, on_finish)
            .await
            .map_err(|e| e.to_string()),
    };

    #[cfg(not(target_os = "linux"))]
    let res: Result<(), String> = update
        .download_and_install(on_chunk, on_finish)
        .await
        .map_err(|e| e.to_string());

    if let Err(err) = res {
        let msg = format!("installation échouée : {err}");
        let release_url = release_url_for_version(&version);
        hub.set_status(UpdateStatus::Error {
            message: msg.clone(),
            release_url,
        });
        return Err(RunaError::Internal { message: msg });
    }

    if let Some(state) = app.try_state::<AppState>()
        && let Err(err) = state.trigger.stop().await
    {
        warn!(?err, "arrêt trigger engine avant restart échoué");
    }

    info!(%version, "mise à jour installée — redémarrage");
    app.restart();
    #[allow(unreachable_code)]
    Ok(())
}

fn inference_busy(app: &AppHandle) -> bool {
    app.try_state::<AppState>()
        .map(|s| s.ai.is_busy())
        .unwrap_or(false)
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    fn tauri_conf_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json")
    }

    fn capabilities_default_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("capabilities/default.json")
    }

    #[test]
    fn test_updater_config_present_and_valid() {
        let conf_str = fs::read_to_string(tauri_conf_path()).expect("tauri.conf.json lisible");
        let conf: serde_json::Value =
            serde_json::from_str(&conf_str).expect("tauri.conf.json JSON valide");

        let create_artifacts = conf["bundle"]["createUpdaterArtifacts"]
            .as_bool()
            .unwrap_or(false);
        assert!(
            create_artifacts,
            "bundle.createUpdaterArtifacts doit être activé pour générer les signatures"
        );

        let pubkey = conf["plugins"]["updater"]["pubkey"]
            .as_str()
            .expect("pubkey configurée");
        assert!(
            !pubkey.trim().is_empty(),
            "pubkey updater ne doit pas être vide"
        );

        assert!(
            pubkey.starts_with("dW50cnVzdGVk"),
            "pubkey minisign doit commencer par le préfixe base64 de 'untrusted comment'"
        );

        let endpoints = conf["plugins"]["updater"]["endpoints"]
            .as_array()
            .expect("endpoints updater configurés");
        assert!(
            !endpoints.is_empty(),
            "au moins un endpoint updater doit être configuré"
        );

        for ep in endpoints {
            let ep_str = ep.as_str().expect("endpoint sous forme de chaîne");
            assert!(
                ep_str.starts_with("https://"),
                "endpoint updater doit être en HTTPS: {ep_str}"
            );
            assert!(
                ep_str.ends_with("/latest.json"),
                "endpoint updater doit cibler latest.json: {ep_str}"
            );
        }

        assert_eq!(
            conf["plugins"]["updater"]["windows"]["installMode"].as_str(),
            Some("passive"),
            "installMode Windows doit être 'passive'"
        );

        let targets = conf["bundle"]["targets"]
            .as_array()
            .expect("bundle.targets configuré");
        let has_rpm = targets.iter().any(|t| t.as_str() == Some("rpm"));
        assert!(has_rpm, "bundle.targets doit inclure 'rpm' pour Fedora");
    }

    #[test]
    fn test_release_url_and_linux_hints() {
        assert_eq!(
            release_url_for_version("1.0.6"),
            "https://github.com/Domaine-Tech/runa/releases/tag/v1.0.6"
        );
        assert_eq!(
            release_url_for_version("v1.0.6"),
            "https://github.com/Domaine-Tech/runa/releases/tag/v1.0.6"
        );
        assert_eq!(release_url_for_version(""), RELEASE_PAGE_URL);

        let rpm_hint = linux_manual_install_hint_for(LinuxPackageKind::Rpm, "1.0.6");
        assert!(rpm_hint.contains("dnf upgrade"));
        assert!(rpm_hint.contains(".rpm"));

        let deb_hint = linux_manual_install_hint_for(LinuxPackageKind::Deb, "1.0.6");
        assert!(deb_hint.contains("apt install"));
        assert!(deb_hint.contains(".deb"));

        assert_eq!(
            linux_updater_target_for("x86_64", LinuxPackageKind::Rpm).as_deref(),
            Some("linux-x86_64-rpm")
        );
        assert_eq!(
            linux_updater_target_for("x86_64", LinuxPackageKind::Deb).as_deref(),
            Some("linux-x86_64-deb")
        );
        assert_eq!(
            linux_updater_target_for("x86_64", LinuxPackageKind::Generic),
            None
        );
        assert_eq!(sanitize_version_for_filename("v1.0.8;rm -rf /"), "1.0.8rm-rf");
    }

    #[test]
    fn test_updater_capabilities_permission_granted() {
        let cap_str = fs::read_to_string(capabilities_default_path())
            .expect("capabilities/default.json lisible");
        let cap: serde_json::Value =
            serde_json::from_str(&cap_str).expect("capabilities/default.json JSON valide");

        let permissions = cap["permissions"]
            .as_array()
            .expect("tableau de permissions");
        let has_updater_perm = permissions
            .iter()
            .any(|p| p.as_str() == Some("updater:default"));
        assert!(
            has_updater_perm,
            "capabilities/default.json doit contenir 'updater:default'"
        );

        let has_dialog_perm = permissions
            .iter()
            .any(|p| p.as_str() == Some("dialog:default"));
        assert!(
            has_dialog_perm,
            "capabilities/default.json doit contenir 'dialog:default'"
        );
    }

    #[test]
    fn test_updater_hub_state_and_busy_guard() {
        let hub = UpdaterHub::new();
        let mut rx = hub.subscribe();
        assert_eq!(hub.current_status(), UpdateStatus::Idle);

        {
            let guard = hub.try_acquire_busy();
            assert!(guard.is_some());
            assert!(hub.try_acquire_busy().is_none(), "double verrou refusé");
        }
        assert!(hub.try_acquire_busy().is_some(), "verrou libéré après drop");

        hub.set_status(UpdateStatus::Checking);
        assert_eq!(hub.current_status(), UpdateStatus::Checking);
        assert_eq!(rx.try_recv().unwrap(), UpdateStatus::Checking);

        hub.set_status(UpdateStatus::UpToDate {
            current_version: "1.0.4".into(),
        });
        assert!(matches!(
            hub.current_status(),
            UpdateStatus::UpToDate { .. }
        ));
    }
}
