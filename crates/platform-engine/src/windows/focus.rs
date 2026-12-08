//! Capture / restauration HWND + caret Windows (S1 capture, S2 restore + caret).
#![allow(unsafe_code)]

use async_trait::async_trait;
use shared_types::{RunaError, ScreenPoint, WindowToken};
use tracing::debug;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentProcessId, GetCurrentThreadId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, BringWindowToTop, GA_ROOT, GUITHREADINFO, GWL_EXSTYLE,
    GetAncestor, GetForegroundWindow, GetGUIThreadInfo, GetWindowLongPtrW,
    GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, IsWindow,
    SPI_GETFOREGROUNDLOCKTIMEOUT, SPI_SETFOREGROUNDLOCKTIMEOUT, SPIF_SENDCHANGE, SW_RESTORE,
    SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowPos, ShowWindow, SystemParametersInfoW,
    WS_EX_TOPMOST,
};

use crate::focus::WindowFocus;

/// Adapter focus Windows.
#[derive(Debug, Default)]
pub struct WindowsFocus;

#[async_trait]
impl WindowFocus for WindowsFocus {
    async fn capture_foreground(&self) -> Result<WindowToken, RunaError> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_invalid() || hwnd.0.is_null() {
            debug!("GetForegroundWindow: aucun HWND (Unknown)");
            return Ok(WindowToken::Unknown);
        }

        // Vérifier que ce n'est pas une fenêtre de Runa elle-même
        let mut pid: u32 = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 && pid == GetCurrentProcessId() {
                debug!(
                    pid,
                    "GetForegroundWindow: fenêtre interne Runa ignorée (Unknown)"
                );
                return Ok(WindowToken::Unknown);
            }
        }

        // Toujours le toplevel : un HWND enfant (edit) casse souvent SetForegroundWindow.
        let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
        let target = if root.is_invalid() || root.0.is_null() {
            hwnd
        } else {
            root
        };
        let raw = target.0 as usize as u64;
        debug!(hwnd = raw, "HWND foreground capturé");
        Ok(WindowToken::Windows { hwnd: raw })
    }

    async fn restore(&self, token: &WindowToken) -> Result<(), RunaError> {
        let WindowToken::Windows { hwnd } = token else {
            return Err(RunaError::WindowFocus {
                message: "jeton de focus Windows attendu".into(),
            });
        };
        let hwnd_raw = *hwnd;
        tokio::task::spawn_blocking(move || restore_hwnd(hwnd_raw))
            .await
            .map_err(|e| RunaError::Internal {
                message: format!("restore focus: {e}"),
            })?
    }

    async fn capture_caret(&self) -> Result<Option<ScreenPoint>, RunaError> {
        tokio::task::spawn_blocking(capture_caret_screen)
            .await
            .map_err(|e| RunaError::Internal {
                message: format!("capture caret: {e}"),
            })
    }

    async fn is_valid(&self, token: &WindowToken) -> bool {
        let WindowToken::Windows { hwnd } = token else {
            return false;
        };
        let h = HWND(*hwnd as *mut std::ffi::c_void);
        unsafe { IsWindow(Some(h)).as_bool() }
    }

    async fn is_foreground(&self, token: &WindowToken) -> bool {
        let WindowToken::Windows { hwnd } = token else {
            return false;
        };
        let target = root_window(HWND(*hwnd as *mut std::ffi::c_void));
        unsafe { IsWindow(Some(target)).as_bool() && is_root_foreground(target) }
    }
}

fn root_window(hwnd: HWND) -> HWND {
    if hwnd.is_invalid() || hwnd.0.is_null() {
        return hwnd;
    }
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    if root.is_invalid() || root.0.is_null() {
        hwnd
    } else {
        root
    }
}

fn is_root_foreground(target_hwnd: HWND) -> bool {
    let fg = unsafe { GetForegroundWindow() };
    let fg_root = root_window(fg);
    !fg_root.is_invalid() && fg_root.0 == target_hwnd.0
}

fn restore_hwnd(hwnd_raw: u64) -> Result<(), RunaError> {
    let hwnd = HWND(hwnd_raw as *mut std::ffi::c_void);
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return Err(RunaError::WindowFocus {
                message: "HWND invalide ou détruit".into(),
            });
        }

        let target_hwnd = root_window(hwnd);

        // 1. Si la fenêtre cible est déjà au premier plan, ne rien perturber.
        if is_root_foreground(target_hwnd) {
            debug!(hwnd = hwnd_raw, "fenêtre cible déjà au premier plan");
            return Ok(());
        }

        // 2. Restaurer uniquement si minimisée (évite d'altérer maximisation / sélection).
        if IsIconic(target_hwnd).as_bool() {
            let _ = ShowWindow(target_hwnd, SW_RESTORE);
        }

        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let lock_guard = ForegroundLockGuard::clear();

        let target_tid = GetWindowThreadProcessId(target_hwnd, None);
        let current_tid = GetCurrentThreadId();
        let foreground = GetForegroundWindow();
        let fg_tid = if foreground.is_invalid() || foreground.0.is_null() {
            0
        } else {
            GetWindowThreadProcessId(foreground, None)
        };

        let mut attached_fg = false;
        if fg_tid != 0 && fg_tid != current_tid {
            attached_fg = AttachThreadInput(current_tid, fg_tid, true).as_bool();
        }
        let mut attached_target = false;
        if target_tid != 0 && target_tid != current_tid && target_tid != fg_tid {
            attached_target = AttachThreadInput(current_tid, target_tid, true).as_bool();
        }

        // Passe 1 (douce) : BringWindowToTop + SetForegroundWindow sans toucher au Z-order topmost.
        let _ = BringWindowToTop(target_hwnd);
        let _ = SetForegroundWindow(target_hwnd);

        for _ in 0..4 {
            if is_root_foreground(target_hwnd) {
                if attached_target {
                    let _ = AttachThreadInput(current_tid, target_tid, false);
                }
                if attached_fg {
                    let _ = AttachThreadInput(current_tid, fg_tid, false);
                }
                drop(lock_guard);
                debug!(hwnd = hwnd_raw, "focus restauré (passe 1)");
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }

        // Passe 2 (repli topmost sécurisé) : ne jamais retirer WS_EX_TOPMOST d'une fenêtre déjà épinglée.
        let already_topmost =
            (GetWindowLongPtrW(target_hwnd, GWL_EXSTYLE) & (WS_EX_TOPMOST.0 as isize)) != 0;
        if !already_topmost {
            let _ = SetWindowPos(
                target_hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE,
            );
            let _ = SetWindowPos(
                target_hwnd,
                Some(HWND_NOTOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE,
            );
        }
        let _ = BringWindowToTop(target_hwnd);
        let _ = SetForegroundWindow(target_hwnd);

        if attached_target {
            let _ = AttachThreadInput(current_tid, target_tid, false);
        }
        if attached_fg {
            let _ = AttachThreadInput(current_tid, fg_tid, false);
        }

        drop(lock_guard);

        // Polling actif (jusqu'à 210 ms) pour confirmer l'activation réelle.
        for _ in 0..14 {
            if is_root_foreground(target_hwnd) {
                debug!(hwnd = hwnd_raw, "focus restauré et confirmé (passe 2)");
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }

        Err(RunaError::WindowFocus {
            message: "focus cible non confirmé".into(),
        })
    }
}

/// Remet `SPI_FOREGROUNDLOCKTIMEOUT` à 0 le temps du restore, puis restaure.
struct ForegroundLockGuard {
    previous: u32,
    active: bool,
}

impl ForegroundLockGuard {
    fn clear() -> Self {
        let mut previous: u32 = 0;
        let ok_get = unsafe {
            SystemParametersInfoW(
                SPI_GETFOREGROUNDLOCKTIMEOUT,
                0,
                Some((&raw mut previous).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS_ZERO,
            )
        }
        .is_ok();
        if !ok_get {
            return Self {
                previous: 0,
                active: false,
            };
        }
        let ok_set = unsafe {
            SystemParametersInfoW(
                SPI_SETFOREGROUNDLOCKTIMEOUT,
                0,
                Some(std::ptr::null_mut()),
                SPIF_SENDCHANGE,
            )
        }
        .is_ok();
        Self {
            previous,
            active: ok_set,
        }
    }
}

impl Drop for ForegroundLockGuard {
    fn drop(&mut self) {
        if !self.active {
            return;
        }
        let timeout = self.previous;
        let _ = unsafe {
            SystemParametersInfoW(
                SPI_SETFOREGROUNDLOCKTIMEOUT,
                0,
                Some(timeout as usize as *mut _),
                SPIF_SENDCHANGE,
            )
        };
    }
}

/// Flag nul pour GET (pas de broadcast).
const SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS_ZERO:
    windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS =
    windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);

fn capture_caret_screen() -> Option<ScreenPoint> {
    unsafe {
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if GetGUIThreadInfo(0, &mut info).is_err() {
            debug!("GetGUIThreadInfo échoué");
            return None;
        }
        if info.hwndCaret.is_invalid() || info.hwndCaret.0.is_null() {
            debug!("pas de hwndCaret");
            return None;
        }
        let mut pt = POINT {
            x: info.rcCaret.left,
            y: info.rcCaret.top,
        };
        if !ClientToScreen(info.hwndCaret, &mut pt).as_bool() {
            debug!("ClientToScreen caret échoué");
            return None;
        }
        debug!(x = pt.x, y = pt.y, "caret écran capturé");
        Some(ScreenPoint { x: pt.x, y: pt.y })
    }
}
