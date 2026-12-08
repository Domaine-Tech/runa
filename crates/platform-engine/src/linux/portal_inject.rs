//! Injection clavier Wayland via portail RemoteDesktop (`ashpd`) avec cache de session,
//! fallback `wtype` (wlroots) et repli propre presse-papiers.

use std::time::Duration;

use ashpd::desktop::{
    PersistMode, Session,
    remote_desktop::{DeviceType, KeyState, RemoteDesktop},
};
use shared_types::RunaError;
use tokio::sync::Mutex;
use tracing::{debug, info, warn};

const KEYSYM_CONTROL_L: i32 = 0xffe3;
const KEYSYM_V: i32 = 0x0076;
const PORTAL_TIMEOUT: Duration = Duration::from_secs(30);

struct PortalSessionState {
    proxy: RemoteDesktop<'static>,
    session: Session<'static, RemoteDesktop<'static>>,
}

/// Injecteur Wayland réutilisant la session RemoteDesktop pour éviter les invites répétées.
#[derive(Default)]
pub struct WaylandInjector {
    session: Mutex<Option<PortalSessionState>>,
    restore_token: Mutex<Option<String>>,
}

impl std::fmt::Debug for WaylandInjector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WaylandInjector").finish_non_exhaustive()
    }
}

impl WaylandInjector {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn paste_clipboard(&self) -> Result<(), RunaError> {
        match self.try_portal_paste().await {
            Ok(()) => return Ok(()),
            Err(err) => {
                debug!(?err, "RemoteDesktop portail indisponible — essai wtype");
            }
        }

        if try_wtype_paste().await {
            return Ok(());
        }

        Err(RunaError::InjectionFallback {
            message: "session Wayland : texte copié — collez avec Ctrl+V".into(),
        })
    }

    async fn try_portal_paste(&self) -> Result<(), RunaError> {
        let mut guard = self.session.lock().await;

        if guard.is_none() {
            let opened = self.open_session().await?;
            *guard = Some(opened);
        }

        if let Some(state) = guard.as_ref() {
            if send_ctrl_v_keysym(&state.proxy, &state.session).await.is_ok() {
                debug!("injection Wayland RemoteDesktop OK");
                return Ok(());
            }
            // Session expirée ou révoquée : invalider et tenter une réouverture unique.
            *guard = None;
        }

        let reopened = self.open_session().await?;
        let res = send_ctrl_v_keysym(&reopened.proxy, &reopened.session).await;
        if res.is_ok() {
            *guard = Some(reopened);
        }
        res
    }

    async fn open_session(&self) -> Result<PortalSessionState, RunaError> {
        let saved_token = self.restore_token.lock().await.clone();
        let fut = async {
            let proxy = RemoteDesktop::new().await?;
            let session = proxy.create_session().await?;
            proxy
                .select_devices(
                    &session,
                    DeviceType::Keyboard.into(),
                    saved_token.as_deref(),
                    PersistMode::ExplicitlyRevoked,
                )
                .await?;
            let response = proxy.start(&session, None).await?.response()?;
            if let Some(token) = response.restore_token() {
                *self.restore_token.lock().await = Some(token.to_string());
            }
            Ok::<_, ashpd::Error>(PortalSessionState { proxy, session })
        };

        match tokio::time::timeout(PORTAL_TIMEOUT, fut).await {
            Ok(Ok(state)) => {
                info!("session Wayland RemoteDesktop ouverte");
                Ok(state)
            }
            Ok(Err(err)) => {
                warn!(?err, "RemoteDesktop refusé ou indisponible");
                Err(RunaError::InjectionFallback {
                    message: format!("RemoteDesktop refusé : {err}"),
                })
            }
            Err(_) => Err(RunaError::InjectionFallback {
                message: "timeout autorisation RemoteDesktop".into(),
            }),
        }
    }
}

async fn send_ctrl_v_keysym(
    proxy: &RemoteDesktop<'_>,
    session: &Session<'_, RemoteDesktop<'_>>,
) -> Result<(), RunaError> {
    let map_err = |e: ashpd::Error| RunaError::InjectionFallback {
        message: format!("RemoteDesktop notify_keyboard_keysym: {e}"),
    };

    proxy
        .notify_keyboard_keysym(session, KEYSYM_CONTROL_L, KeyState::Pressed)
        .await
        .map_err(map_err)?;
    tokio::time::sleep(Duration::from_millis(12)).await;

    proxy
        .notify_keyboard_keysym(session, KEYSYM_V, KeyState::Pressed)
        .await
        .map_err(map_err)?;
    tokio::time::sleep(Duration::from_millis(12)).await;

    proxy
        .notify_keyboard_keysym(session, KEYSYM_V, KeyState::Released)
        .await
        .map_err(map_err)?;
    tokio::time::sleep(Duration::from_millis(12)).await;

    proxy
        .notify_keyboard_keysym(session, KEYSYM_CONTROL_L, KeyState::Released)
        .await
        .map_err(map_err)?;

    Ok(())
}

async fn try_wtype_paste() -> bool {
    tokio::task::spawn_blocking(|| {
        std::process::Command::new("wtype")
            .args(["-M", "ctrl", "-k", "v", "-m", "ctrl"])
            .status()
            .is_ok_and(|s| s.success())
    })
    .await
    .unwrap_or(false)
}
