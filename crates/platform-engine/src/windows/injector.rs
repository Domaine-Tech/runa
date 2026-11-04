//! Injection Ctrl+V via SendInput avec cadence et attente du relâchement de touche (S2).
#![allow(unsafe_code)]

use std::time::Duration;

use async_trait::async_trait;
use shared_types::RunaError;
use tracing::debug;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RETURN, VK_RWIN,
    VK_SHIFT, VK_V,
};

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

fn key_input(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    let flags = if up {
        KEYEVENTF_KEYUP
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn is_key_physically_down(vk: VIRTUAL_KEY) -> bool {
    let state = unsafe { GetAsyncKeyState(vk.0 as i32) };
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
            message: format!("SendInput incomplet ({sent}/{})", inputs.len()),
        });
    }
    Ok(())
}

fn send_ctrl_v() -> Result<(), RunaError> {
    // 1. Attendre que la touche Entrée physique soit relâchée pour éviter Ctrl+Entrée
    wait_for_key_release(VK_RETURN, Duration::from_millis(200));
    if is_key_physically_down(VK_RETURN) {
        let _ = send_inputs_slice(&[key_input(VK_RETURN, true)]);
    }

    // 2. Relâcher d'éventuels modificateurs résiduels (Alt, Shift, Win) qui altéreraient Ctrl+V
    if is_key_physically_down(VK_MENU) {
        let _ = send_inputs_slice(&[key_input(VK_MENU, true)]);
    }
    if is_key_physically_down(VK_SHIFT) {
        let _ = send_inputs_slice(&[key_input(VK_SHIFT, true)]);
    }
    if is_key_physically_down(VK_LWIN) {
        let _ = send_inputs_slice(&[key_input(VK_LWIN, true)]);
    }
    if is_key_physically_down(VK_RWIN) {
        let _ = send_inputs_slice(&[key_input(VK_RWIN, true)]);
    }

    // 3. Injection cadencée : Ctrl Down -> pause -> V Down/Up -> pause -> Ctrl Up
    send_inputs_slice(&[key_input(VK_CONTROL, false)])?;
    std::thread::sleep(Duration::from_millis(10));

    send_inputs_slice(&[key_input(VK_V, false), key_input(VK_V, true)])?;
    std::thread::sleep(Duration::from_millis(10));

    send_inputs_slice(&[key_input(VK_CONTROL, true)])?;

    debug!("SendInput Ctrl+V cadencé OK");
    Ok(())
}
