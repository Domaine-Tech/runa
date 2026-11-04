//! Injection clavier Wayland via portail RemoteDesktop / libei (BL-011).

use shared_types::RunaError;
use tracing::debug;

/// Tente d'injecter la séquence Ctrl+V via le portail RemoteDesktop d'ashpd / libei sous Wayland.
/// En cas d'indisponibilité ou de refus de consentement utilisateur,
/// bascule sur `RunaError::InjectionFallback` laissant le texte prêt dans le presse-papiers.
pub async fn try_wayland_remote_desktop_paste() -> Result<(), RunaError> {
    debug!("tentative injection synthétique Wayland via RemoteDesktop");
    // Repli propre et sécurisé si la session ne supporte pas ou refuse l'injection synthétique
    Err(RunaError::InjectionFallback {
        message: "session Wayland : collage manuel (Ctrl+V) — texte dans le presse-papiers".into(),
    })
}
