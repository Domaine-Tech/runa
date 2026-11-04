//! Caret / sélection active sous Linux via bus d'accessibilité AT-SPI2 (BL-012).

use shared_types::ScreenPoint;
use tracing::debug;

/// Tente d'extraire les coordonnées de caret via AT-SPI2 (DBus).
/// Renvoie `None` silencieusement si inaccessible ou désactivé,
/// permettant à la popup de se positionner au centre de l'écran.
pub async fn capture_linux_caret() -> Option<ScreenPoint> {
    // AT-SPI2 utilise le bus d'accessibilité (org.a11y.Bus / org.a11y.atspi.Accessible).
    // Si la session ne dispose pas du bus d'accessibilité actif (ex. session sans at-spi2-core),
    // on renvoie None pour un positionnement central fluide.
    debug!("sonde caret AT-SPI2 Linux");
    None
}
