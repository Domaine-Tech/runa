//! Adapter Linux Wayland / X11 — chaîne data-control → XFixes → evdev → portail.

mod caret_atspi;
mod evdev;
mod portal;
mod portal_inject;
mod probe;
mod session;
mod wayland;
mod x11;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender as StdSender;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use shared_types::{LinuxTriggerInfo, RunaError, ScreenPoint, TriggerConfig, WindowToken};
use tokio::sync::mpsc;
use tracing::{info, warn};

use crate::clipboard::{ClipboardImpulse, ClipboardWatcher};
use crate::focus::WindowFocus;
use crate::injector::TextInjector;
use crate::linux_select::{
    ClipboardBackend, ProbeInputs, ProbeResult, SelectFailure, SessionKind,
    select_clipboard_backend,
};

const SUPPRESS_WRITE_MS: u64 = 350;

#[derive(Clone)]
enum ClipCmdTx {
    Wayland(StdSender<wayland::ClipCmd>),
    X11(StdSender<x11::ClipCmd>),
}

struct ClipboardRuntime {
    cmd: Option<ClipCmdTx>,
    clip_join: Option<JoinHandle<()>>,
    evdev_stop: Option<Arc<std::sync::atomic::AtomicBool>>,
    evdev_join: Option<JoinHandle<()>>,
    portal_stop: Option<Arc<std::sync::atomic::AtomicBool>>,
}

pub struct LinuxClipboard {
    evdev_opt_in: AtomicBool,
    portal_shortcut: Mutex<String>,
    suppress_until_ms: Arc<AtomicU64>,
    runtime: Mutex<Option<ClipboardRuntime>>,
    starting: AtomicU64, // 0/1 as bool to avoid AtomicBool + extra
    backend_desc: Mutex<String>,
    evdev_active: AtomicBool,
    has_data_control: AtomicBool,
}

impl LinuxClipboard {
    pub fn new(trigger: &TriggerConfig) -> Self {
        Self {
            evdev_opt_in: AtomicBool::new(trigger.linux_evdev_opt_in),
            portal_shortcut: Mutex::new(trigger.linux_portal_shortcut.clone()),
            suppress_until_ms: Arc::new(AtomicU64::new(0)),
            runtime: Mutex::new(None),
            starting: AtomicU64::new(0),
            backend_desc: Mutex::new("Inactif".into()),
            evdev_active: AtomicBool::new(false),
            has_data_control: AtomicBool::new(false),
        }
    }

    fn current_portal_shortcut(&self) -> String {
        self.portal_shortcut
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "CTRL+SHIFT+SPACE".into())
    }

    fn arm_suppress(&self) {
        let until = now_epoch_ms().saturating_add(SUPPRESS_WRITE_MS);
        self.suppress_until_ms.store(until, Ordering::SeqCst);
    }

    fn set_backend_desc(&self, label: String) {
        if let Ok(mut guard) = self.backend_desc.lock() {
            *guard = label;
        }
    }
}

impl std::fmt::Debug for LinuxClipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinuxClipboard")
            .field("evdev_opt_in", &self.evdev_opt_in.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[async_trait]
impl ClipboardWatcher for LinuxClipboard {
    async fn start(&self, tx: mpsc::Sender<ClipboardImpulse>) -> Result<(), RunaError> {
        if self
            .starting
            .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(RunaError::Clipboard {
                message: "listener Linux déjà en cours de démarrage".into(),
            });
        }
        let result = self.start_inner(tx).await;
        self.starting.store(0, Ordering::SeqCst);
        result
    }

    async fn stop(&self) -> Result<(), RunaError> {
        let runtime = {
            let mut guard = self.runtime.lock().map_err(|_| RunaError::Internal {
                message: "mutex clipboard Linux empoisonné".into(),
            })?;
            guard.take()
        };
        let Some(runtime) = runtime else {
            return Ok(());
        };
        self.evdev_active.store(false, Ordering::SeqCst);
        self.set_backend_desc("Inactif".into());

        if let Some(stop) = runtime.portal_stop {
            portal::stop_portal(&stop);
        }
        if let Some(stop) = &runtime.evdev_stop
            && let Some(join) = runtime.evdev_join
        {
            evdev::stop_listener(stop, join);
        }
        match (runtime.cmd, runtime.clip_join) {
            (Some(ClipCmdTx::Wayland(tx)), Some(join)) => {
                wayland::stop_watcher(tx, join);
            }
            (Some(ClipCmdTx::X11(tx)), Some(join)) => {
                x11::stop_watcher(tx, join);
            }
            (_, Some(join)) => {
                let _ = join.join();
            }
            _ => {}
        }
        Ok(())
    }

    async fn read_text(&self) -> Result<String, RunaError> {
        let cmd = {
            let guard = self.runtime.lock().map_err(|_| RunaError::Internal {
                message: "mutex clipboard Linux empoisonné".into(),
            })?;
            guard.as_ref().and_then(|r| match &r.cmd {
                Some(ClipCmdTx::Wayland(tx)) => Some(ClipCmdTx::Wayland(tx.clone())),
                Some(ClipCmdTx::X11(tx)) => Some(ClipCmdTx::X11(tx.clone())),
                None => None,
            })
        };
        match cmd {
            Some(ClipCmdTx::Wayland(tx)) => {
                tokio::task::spawn_blocking(move || wayland::cmd_read(&tx))
                    .await
                    .map_err(|e| RunaError::Internal {
                        message: format!("lecture wayland: {e}"),
                    })?
            }
            Some(ClipCmdTx::X11(tx)) => tokio::task::spawn_blocking(move || x11::cmd_read(&tx))
                .await
                .map_err(|e| RunaError::Internal {
                    message: format!("lecture x11: {e}"),
                })?,
            None => tokio::task::spawn_blocking(read_clipboard_cli)
                .await
                .map_err(|e| RunaError::Internal {
                    message: format!("lecture clipboard CLI: {e}"),
                })?,
        }
    }

    async fn write_text(&self, text: &str) -> Result<(), RunaError> {
        self.arm_suppress();
        let owned = text.to_owned();
        let cmd = {
            let guard = self.runtime.lock().map_err(|_| RunaError::Internal {
                message: "mutex clipboard Linux empoisonné".into(),
            })?;
            guard.as_ref().and_then(|r| match &r.cmd {
                Some(ClipCmdTx::Wayland(tx)) => Some(ClipCmdTx::Wayland(tx.clone())),
                Some(ClipCmdTx::X11(tx)) => Some(ClipCmdTx::X11(tx.clone())),
                None => None,
            })
        };
        let res = match cmd {
            Some(ClipCmdTx::Wayland(tx)) => {
                tokio::task::spawn_blocking(move || wayland::cmd_write(&tx, owned))
                    .await
                    .map_err(|e| RunaError::Internal {
                        message: format!("écriture wayland: {e}"),
                    })?
            }
            Some(ClipCmdTx::X11(tx)) => {
                tokio::task::spawn_blocking(move || x11::cmd_write(&tx, owned))
                    .await
                    .map_err(|e| RunaError::Internal {
                        message: format!("écriture x11: {e}"),
                    })?
            }
            None => tokio::task::spawn_blocking(move || write_clipboard_cli(&owned))
                .await
                .map_err(|e| RunaError::Internal {
                    message: format!("écriture clipboard CLI: {e}"),
                })?,
        };
        self.arm_suppress();
        res
    }

    fn backend_label(&self) -> String {
        self.backend_desc
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "Linux".into())
    }

    fn min_interval_ms(&self) -> u64 {
        if self.evdev_active.load(Ordering::Relaxed) {
            45
        } else {
            85
        }
    }

    fn cooldown_ms(&self) -> u64 {
        500
    }

    async fn verify_clipboard_ready(&self, _seq_before: Option<u64>) -> bool {
        for attempt in 0..3 {
            if attempt > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(30)).await;
            }
            if let Ok(text) = self.read_text().await
                && !text.trim().is_empty()
            {
                return true;
            }
        }
        false
    }

    fn linux_trigger_info(&self) -> Option<LinuxTriggerInfo> {
        let session_type = match session::detect_session() {
            SessionKind::Wayland => "wayland",
            SessionKind::X11Pure => "x11",
            SessionKind::Unknown => "unknown",
        }
        .to_string();
        let evdev_accessible = evdev::probe_evdev_access();
        let input_group_command = if evdev_accessible {
            None
        } else {
            Some("sudo usermod -aG input $USER".into())
        };
        Some(LinuxTriggerInfo {
            session_type,
            has_data_control: self.has_data_control.load(Ordering::Relaxed),
            evdev_opt_in: self.evdev_opt_in.load(Ordering::Relaxed),
            evdev_accessible,
            portal_shortcut: self.current_portal_shortcut(),
            input_group_command,
        })
    }

    fn update_linux_options(&self, evdev_opt_in: bool, portal_shortcut: String) {
        self.evdev_opt_in.store(evdev_opt_in, Ordering::SeqCst);
        if let Ok(mut guard) = self.portal_shortcut.lock() {
            *guard = portal_shortcut;
        }
    }
}

impl LinuxClipboard {
    async fn start_inner(&self, tx: mpsc::Sender<ClipboardImpulse>) -> Result<(), RunaError> {
        {
            let guard = self.runtime.lock().map_err(|_| RunaError::Internal {
                message: "mutex clipboard Linux empoisonné".into(),
            })?;
            if guard.is_some() {
                return Err(RunaError::Clipboard {
                    message: "listener Linux déjà démarré".into(),
                });
            }
        }

        let session = session::detect_session();
        let (ext, wlr) = probe::probe_data_control();
        let has_dc = ext == ProbeResult::Available || wlr == ProbeResult::Available;
        self.has_data_control.store(has_dc, Ordering::SeqCst);
        let evdev_opt_in = self.evdev_opt_in.load(Ordering::SeqCst);
        let inputs = ProbeInputs {
            session,
            ext_data_control: ext,
            wlr_data_control: wlr,
            linux_evdev_opt_in: evdev_opt_in,
        };
        let backend_result = select_clipboard_backend(inputs);
        match &backend_result {
            Err(SelectFailure::Unsupported) => {
                return Err(RunaError::unsupported(
                    "session Linux sans affichage ni fallback clipboard",
                ));
            }
            Err(SelectFailure::NeedEvdevOptIn) => {
                info!(
                    ?session,
                    "aucun data-control / X11 — tentative portail GlobalShortcuts"
                );
            }
            Ok(backend) => {
                info!(?backend, ?session, "backend clipboard Linux sélectionné");
            }
        }

        let suppress = Arc::clone(&self.suppress_until_ms);
        let mut runtime = ClipboardRuntime {
            cmd: None,
            clip_join: None,
            evdev_stop: None,
            evdev_join: None,
            portal_stop: None,
        };
        let mut clipboard_ok = false;
        let mut label: Option<String> = None;
        let mut evdev_error: Option<String> = None;

        match backend_result {
            Ok(backend @ (ClipboardBackend::ExtDataControl | ClipboardBackend::WlrDataControl)) => {
                match wayland::spawn_watcher(backend, tx.clone(), Arc::clone(&suppress), true) {
                    Ok((cmd, join)) => {
                        runtime.cmd = Some(ClipCmdTx::Wayland(cmd));
                        runtime.clip_join = Some(join);
                        clipboard_ok = true;
                        label = Some(if matches!(backend, ClipboardBackend::ExtDataControl) {
                            "Wayland (ext-data-control)".into()
                        } else {
                            "Wayland (wlr-data-control)".into()
                        });
                    }
                    Err(err) => {
                        warn!(?err, "watcher Wayland data-control non démarré");
                    }
                }
            }
            Ok(ClipboardBackend::XFixes) => {
                match x11::spawn_watcher(tx.clone(), Arc::clone(&suppress), true) {
                    Ok((cmd, join)) => {
                        runtime.cmd = Some(ClipCmdTx::X11(cmd));
                        runtime.clip_join = Some(join);
                        clipboard_ok = true;
                        label = Some("X11 (XFixes)".into());
                    }
                    Err(err) => {
                        warn!(?err, "watcher XFixes non démarré");
                    }
                }
            }
            Ok(ClipboardBackend::Evdev) => match evdev::spawn_listener(tx.clone()) {
                Ok((stop, join)) => {
                    runtime.evdev_stop = Some(stop);
                    runtime.evdev_join = Some(join);
                    self.evdev_active.store(true, Ordering::SeqCst);
                    clipboard_ok = true;
                    label = Some("Linux (evdev Ctrl+C)".into());
                    if session::has_x11_display()
                        && let Ok((cmd, cjoin)) = x11::spawn_watcher(tx.clone(), suppress, false)
                    {
                        runtime.cmd = Some(ClipCmdTx::X11(cmd));
                        runtime.clip_join = Some(cjoin);
                    }
                }
                Err(err) => {
                    warn!(
                        ?err,
                        "evdev non démarré — portail GlobalShortcuts peut prendre le relais"
                    );
                    evdev_error = Some(err.to_string());
                }
            },
            Err(SelectFailure::NeedEvdevOptIn) => {}
            Err(SelectFailure::Unsupported) => {}
        }

        let portal_shortcut = self.current_portal_shortcut();
        let portal_ok = match portal::spawn_portal_listener(&portal_shortcut, tx).await {
            Ok(stop) => {
                runtime.portal_stop = Some(stop);
                true
            }
            Err(err @ RunaError::Config { .. }) => {
                warn!(?err, "portail GlobalShortcuts ignoré (raccourci invalide)");
                false
            }
            Err(err) => {
                warn!(?err, "portail GlobalShortcuts non démarré");
                false
            }
        };

        if !clipboard_ok && !portal_ok {
            let message = if let Some(ev_err) = evdev_error {
                format!("{ev_err} — reconnectez votre session GNOME après `usermod -aG input`")
            } else {
                "aucun data-control / X11 : activez l’option evdev (groupe input) dans Paramètres > Système".into()
            };
            return Err(RunaError::PlatformPermission { message });
        }

        let final_label = match (label, portal_ok) {
            (Some(l), true) => format!("{l} + Portail"),
            (Some(l), false) => l,
            (None, true) => "Portail GlobalShortcuts".into(),
            (None, false) => "Inactif".into(),
        };
        self.set_backend_desc(final_label);

        let mut guard = self.runtime.lock().map_err(|_| RunaError::Internal {
            message: "mutex clipboard Linux empoisonné".into(),
        })?;
        *guard = Some(runtime);
        Ok(())
    }
}

fn read_clipboard_cli() -> Result<String, RunaError> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        let out = std::process::Command::new("wl-paste")
            .arg("--no-newline")
            .output()
            .map_err(|e| RunaError::Clipboard {
                message: format!(
                    "wl-paste indisponible ({e}) — installez `wl-clipboard` pour lire le presse-papiers"
                ),
            })?;
        if out.status.success() {
            return String::from_utf8(out.stdout).map_err(|e| RunaError::Clipboard {
                message: format!("utf-8 wl-paste: {e}"),
            });
        }
        return Ok(String::new());
    }
    if std::env::var_os("DISPLAY").is_some() {
        let out = std::process::Command::new("xclip")
            .args(["-o", "-selection", "clipboard"])
            .output()
            .map_err(|e| RunaError::Clipboard {
                message: format!("xclip indisponible ({e})"),
            })?;
        if out.status.success() {
            return String::from_utf8(out.stdout).map_err(|e| RunaError::Clipboard {
                message: format!("utf-8 xclip: {e}"),
            });
        }
        return Ok(String::new());
    }
    Err(RunaError::Clipboard {
        message: "pas de backend clipboard pour la lecture".into(),
    })
}

fn write_clipboard_cli(text: &str) -> Result<(), RunaError> {
    use std::io::Write;
    let (prog, args): (&str, &[&str]) = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        ("wl-copy", &[])
    } else if std::env::var_os("DISPLAY").is_some() {
        ("xclip", &["-i", "-selection", "clipboard"])
    } else {
        return Err(RunaError::Clipboard {
            message: "pas de backend clipboard pour l'écriture".into(),
        });
    };

    let mut child = std::process::Command::new(prog)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| RunaError::Clipboard {
            message: format!("{prog} indisponible ({e})"),
        })?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(text.as_bytes()).map_err(|e| RunaError::Clipboard {
            message: format!("écriture {prog}: {e}"),
        })?;
    }
    let status = child.wait().map_err(|e| RunaError::Clipboard {
        message: format!("attente {prog}: {e}"),
    })?;
    if !status.success() {
        return Err(RunaError::Clipboard {
            message: format!("{prog} a retourné un code d'erreur"),
        });
    }
    Ok(())
}

#[derive(Debug, Default)]
pub struct LinuxFocus;

impl LinuxFocus {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl WindowFocus for LinuxFocus {
    async fn capture_foreground(&self) -> Result<WindowToken, RunaError> {
        if session::has_x11_display()
            && let Ok(token) = tokio::task::spawn_blocking(x11::capture_foreground_window)
                .await
                .map_err(|e| RunaError::Internal {
                    message: format!("capture focus: {e}"),
                })?
            && !matches!(token, WindowToken::Unknown)
        {
            return Ok(token);
        }
        // Sur Wayland natif (Sway/GNOME/KDE sans fenêtre X11 active), activer le bouton
        // Remplacer avec un jeton Linux générique ; le masquage de la popup rend le focus.
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return Ok(WindowToken::Linux {
                pid: 0,
                window_id: None,
            });
        }
        Ok(WindowToken::Unknown)
    }

    async fn restore(&self, token: &WindowToken) -> Result<(), RunaError> {
        if !session::can_xtest_inject() {
            return Ok(());
        }
        let token = token.clone();
        tokio::task::spawn_blocking(move || x11::restore_focus(&token))
            .await
            .map_err(|e| RunaError::Internal {
                message: format!("restore focus: {e}"),
            })?
    }

    async fn capture_caret(&self) -> Result<Option<ScreenPoint>, RunaError> {
        Ok(caret_atspi::capture_linux_caret().await)
    }

    async fn is_valid(&self, token: &WindowToken) -> bool {
        if session::can_xtest_inject() {
            let token = token.clone();
            return tokio::task::spawn_blocking(move || x11::is_window_valid(&token))
                .await
                .unwrap_or(false);
        }
        matches!(token, WindowToken::Linux { .. })
    }

    async fn is_foreground(&self, token: &WindowToken) -> bool {
        if session::can_xtest_inject() {
            let token = token.clone();
            return tokio::task::spawn_blocking(move || x11::is_window_foreground(&token))
                .await
                .unwrap_or(false);
        }
        matches!(token, WindowToken::Linux { .. })
    }
}

#[derive(Debug, Default)]
pub struct LinuxInjector {
    wayland: portal_inject::WaylandInjector,
}

impl LinuxInjector {
    pub fn new() -> Self {
        Self {
            wayland: portal_inject::WaylandInjector::new(),
        }
    }
}

#[async_trait]
impl TextInjector for LinuxInjector {
    async fn paste_clipboard(&self) -> Result<(), RunaError> {
        if session::can_xtest_inject() {
            return tokio::task::spawn_blocking(x11::paste_ctrl_v)
                .await
                .map_err(|e| RunaError::Internal {
                    message: format!("injection: {e}"),
                })?;
        }
        self.wayland.paste_clipboard().await
    }
}
