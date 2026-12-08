//! Injection Ctrl+V via SendInput avec détection UIPI, scancodes matériels et relâchement des touches.
#![allow(unsafe_code)]

use std::time::Duration;

use async_trait::async_trait;
use shared_types::RunaError;
use tracing::debug;
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_C, VK_LBUTTON,
    VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT,
    VK_RWIN, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::injector::TextInjector;

/// Adapter injection clavier Windows.
#[derive(Debug, Default)]
pub struct WindowsInjector;

#[async_trait]
impl TextInjector for WindowsInjector {
    async fn paste_clipboard(&self) -> Result<(), RunaError> {
        tokio::task::spawn_blocking(send_ctrl_v)
            .await
            .map_err(|e| RunaError::Internal {
                message: format!("SendInput: {e}"),
            })?
    }
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0.0.is_null() {
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

fn is_token_elevated(process_handle: HANDLE) -> Result<bool, windows::core::Error> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(process_handle, TOKEN_QUERY, &mut token) }?;
    let _token_guard = OwnedHandle(token);

    let mut elevation = TOKEN_ELEVATION::default();
    let mut returned = 0u32;
    unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )?;
    }
    Ok(elevation.TokenIsElevated != 0)
}

fn check_uipi_elevation() -> Result<(), RunaError> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() || hwnd.0.is_null() {
        return Ok(());
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == unsafe { GetCurrentProcessId() } {
        return Ok(());
    }

    if is_token_elevated(unsafe { GetCurrentProcess() }).unwrap_or(false) {
        return Ok(());
    }

    match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(proc_handle) => {
            let _proc_guard = OwnedHandle(proc_handle);
            if is_token_elevated(proc_handle).unwrap_or(false) {
                return Err(RunaError::InjectionFallback {
                    message: "fenêtre cible en mode administrateur — texte copié, collez avec Ctrl+V"
                        .into(),
                });
            }
            Ok(())
        }
        Err(err) if err.code() == ERROR_ACCESS_DENIED.to_hresult() => {
            Err(RunaError::InjectionFallback {
                message: "fenêtre cible en mode administrateur — texte copié, collez avec Ctrl+V"
                    .into(),
            })
        }
        Err(_) => Ok(()),
    }
}

fn key_input(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    let flags = if up {
        KEYEVENTF_KEYUP
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    let scan = unsafe { MapVirtualKeyW(u32::from(vk.0), MAPVK_VK_TO_VSC) as u16 };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn is_key_physically_down(vk: VIRTUAL_KEY) -> bool {
    let state = unsafe { GetAsyncKeyState(i32::from(vk.0)) };
    (state as u16 & 0x8000) != 0
}

fn wait_for_key_release(vk: VIRTUAL_KEY, max_wait: Duration) {
    let start = std::time::Instant::now();
    while is_key_physically_down(vk) && start.elapsed() < max_wait {
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn send_inputs_slice(inputs: &[INPUT]) -> Result<(), RunaError> {
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(RunaError::InjectionFallback {
            message: format!("SendInput bloqué ({sent}/{}) — texte copié, collez avec Ctrl+V", inputs.len()),
        });
    }
    Ok(())
}

fn send_ctrl_v() -> Result<(), RunaError> {
    check_uipi_elevation()?;

    // 1. Attendre le relâchement des touches utilisateur (Entrée, clic, Ctrl+C résiduel).
    for vk in [VK_RETURN, VK_LBUTTON, VK_LCONTROL, VK_RCONTROL, VK_C] {
        wait_for_key_release(vk, Duration::from_millis(220));
    }
    if is_key_physically_down(VK_RETURN) {
        let _ = send_inputs_slice(&[key_input(VK_RETURN, true)]);
    }

    // 2. Relâcher d'éventuels modificateurs résiduels qui altéreraient Ctrl+V.
    for mod_vk in [
        VK_LSHIFT,
        VK_RSHIFT,
        VK_LMENU,
        VK_RMENU,
        VK_LWIN,
        VK_RWIN,
        VK_RCONTROL,
    ] {
        if is_key_physically_down(mod_vk) {
            let _ = send_inputs_slice(&[key_input(mod_vk, true)]);
        }
    }

    // 3. Injection cadencée en 4 temps avec scancodes matériels réels.
    send_inputs_slice(&[key_input(VK_LCONTROL, false)])?;
    std::thread::sleep(Duration::from_millis(15));

    send_inputs_slice(&[key_input(VK_V, false)])?;
    std::thread::sleep(Duration::from_millis(15));

    send_inputs_slice(&[key_input(VK_V, true)])?;
    std::thread::sleep(Duration::from_millis(15));

    send_inputs_slice(&[key_input(VK_LCONTROL, true)])?;

    debug!("SendInput Ctrl+V cadencé en 4 temps OK");
    Ok(())
}
