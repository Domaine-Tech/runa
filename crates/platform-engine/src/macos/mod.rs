//! Adapter macOS — presse-papiers (`pbpaste`/`pbcopy`), focus (`System Events`) et collage (`Cmd+V`).

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use async_trait::async_trait;
use shared_types::{RunaError, ScreenPoint, WindowToken};
use tokio::sync::mpsc;
use tracing::debug;

use crate::clipboard::{ClipboardImpulse, ClipboardWatcher};
use crate::focus::WindowFocus;
use crate::injector::TextInjector;

#[derive(Debug, Default)]
pub struct MacosClipboard;

#[async_trait]
impl ClipboardWatcher for MacosClipboard {
    async fn start(&self, _tx: mpsc::Sender<ClipboardImpulse>) -> Result<(), RunaError> {
        Err(RunaError::unsupported(
            "macOS NSPasteboard changeCount polling différé (S6)",
        ))
    }

    async fn stop(&self) -> Result<(), RunaError> {
        Ok(())
    }

    async fn read_text(&self) -> Result<String, RunaError> {
        tokio::task::spawn_blocking(|| {
            let output = Command::new("pbpaste")
                .env("LANG", "en_US.UTF-8")
                .output()
                .map_err(|e| RunaError::Clipboard {
                    message: format!("pbpaste: {e}"),
                })?;
            if !output.status.success() {
                return Err(RunaError::Clipboard {
                    message: "pbpaste a échoué".into(),
                });
            }
            String::from_utf8(output.stdout).map_err(|e| RunaError::Clipboard {
                message: format!("utf-8 pbpaste: {e}"),
            })
        })
        .await
        .map_err(|e| RunaError::Internal {
            message: format!("lecture clipboard macOS: {e}"),
        })?
    }

    async fn write_text(&self, text: &str) -> Result<(), RunaError> {
        let owned = text.to_owned();
        tokio::task::spawn_blocking(move || {
            let mut child = Command::new("pbcopy")
                .env("LANG", "en_US.UTF-8")
                .stdin(Stdio::piped())
                .spawn()
                .map_err(|e| RunaError::Clipboard {
                    message: format!("pbcopy: {e}"),
                })?;
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(owned.as_bytes())
                    .map_err(|e| RunaError::Clipboard {
                        message: format!("écriture pbcopy: {e}"),
                    })?;
            }
            let status = child.wait().map_err(|e| RunaError::Clipboard {
                message: format!("attente pbcopy: {e}"),
            })?;
            if !status.success() {
                return Err(RunaError::Clipboard {
                    message: "pbcopy a échoué".into(),
                });
            }
            Ok(())
        })
        .await
        .map_err(|e| RunaError::Internal {
            message: format!("écriture clipboard macOS: {e}"),
        })?
    }
}

#[derive(Debug, Default)]
pub struct MacosFocus;

fn query_frontmost_pid() -> Result<Option<u32>, RunaError> {
    let output = Command::new("osascript")
        .args([
            "-e",
            "tell application \"System Events\" to get unix id of first application process whose frontmost is true",
        ])
        .output()
        .map_err(|e| RunaError::WindowFocus {
            message: format!("osascript focus: {e}"),
        })?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(RunaError::WindowFocus {
            message: format!("capture focus macOS refusée : {}", err.trim()),
        });
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    Ok(raw.trim().parse::<u32>().ok())
}

#[async_trait]
impl WindowFocus for MacosFocus {
    async fn capture_foreground(&self) -> Result<WindowToken, RunaError> {
        tokio::task::spawn_blocking(|| match query_frontmost_pid()? {
            Some(pid) if pid != 0 && pid != std::process::id() => Ok(WindowToken::Macos { pid }),
            _ => Ok(WindowToken::Unknown),
        })
        .await
        .map_err(|e| RunaError::Internal {
            message: format!("capture focus macOS: {e}"),
        })?
    }

    async fn restore(&self, token: &WindowToken) -> Result<(), RunaError> {
        let WindowToken::Macos { pid } = token else {
            return Err(RunaError::WindowFocus {
                message: "jeton de focus macOS attendu".into(),
            });
        };
        let target_pid = *pid;
        tokio::task::spawn_blocking(move || {
            if target_pid == 0 {
                return Err(RunaError::WindowFocus {
                    message: "PID cible macOS nul".into(),
                });
            }
            if query_frontmost_pid().ok().flatten() == Some(target_pid) {
                return Ok(());
            }

            let script = format!(
                "tell application \"System Events\" to set frontmost of (first application process whose unix id is {target_pid}) to true"
            );
            let output = Command::new("osascript")
                .args(["-e", &script])
                .output()
                .map_err(|e| RunaError::WindowFocus {
                    message: format!("osascript restore: {e}"),
                })?;
            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr);
                return Err(RunaError::WindowFocus {
                    message: format!("restauration focus macOS échouée : {}", err.trim()),
                });
            }

            for _ in 0..14 {
                if query_frontmost_pid().ok().flatten() == Some(target_pid) {
                    debug!(pid = target_pid, "focus macOS restauré et confirmé");
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(15));
            }

            Err(RunaError::WindowFocus {
                message: "focus macOS cible non confirmé".into(),
            })
        })
        .await
        .map_err(|e| RunaError::Internal {
            message: format!("restore focus macOS: {e}"),
        })?
    }

    async fn capture_caret(&self) -> Result<Option<ScreenPoint>, RunaError> {
        Ok(None)
    }

    async fn is_valid(&self, token: &WindowToken) -> bool {
        let WindowToken::Macos { pid } = token else {
            return false;
        };
        let target_pid = *pid;
        if target_pid == 0 {
            return false;
        }
        tokio::task::spawn_blocking(move || {
            Command::new("ps")
                .args(["-p", &target_pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        })
        .await
        .unwrap_or(false)
    }

    async fn is_foreground(&self, token: &WindowToken) -> bool {
        let WindowToken::Macos { pid } = token else {
            return false;
        };
        let target_pid = *pid;
        if target_pid == 0 {
            return false;
        }
        tokio::task::spawn_blocking(move || {
            query_frontmost_pid().ok().flatten() == Some(target_pid)
        })
        .await
        .unwrap_or(false)
    }
}

#[derive(Debug, Default)]
pub struct MacosInjector;

#[async_trait]
impl TextInjector for MacosInjector {
    async fn paste_clipboard(&self) -> Result<(), RunaError> {
        tokio::task::spawn_blocking(|| {
            let output = Command::new("osascript")
                .args([
                    "-e",
                    "tell application \"System Events\" to keystroke \"v\" using command down",
                ])
                .output()
                .map_err(|e| RunaError::InjectionFallback {
                    message: format!(
                        "injection macOS indisponible — texte copié, collez avec Cmd+V ({e})"
                    ),
                })?;

            if output.status.success() {
                debug!("macOS System Events Cmd+V OK");
                return Ok(());
            }

            let stderr = String::from_utf8_lossy(&output.stderr);
            let lower = stderr.to_ascii_lowercase();
            if lower.contains("1002") || lower.contains("not allowed") || lower.contains("assistive")
            {
                return Err(RunaError::InjectionFallback {
                    message: "Accessibilité macOS requise — texte copié, collez avec Cmd+V".into(),
                });
            }

            Err(RunaError::InjectionFallback {
                message: format!(
                    "collage macOS refusé — texte copié, collez avec Cmd+V ({})",
                    stderr.trim()
                ),
            })
        })
        .await
        .map_err(|e| RunaError::Internal {
            message: format!("injection macOS: {e}"),
        })?
    }
}
