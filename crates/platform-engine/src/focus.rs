use async_trait::async_trait;
use shared_types::{RunaError, ScreenPoint, WindowToken};

/// Port de capture / restauration de la fenêtre active.
#[async_trait]
pub trait WindowFocus: Send + Sync {
    async fn capture_foreground(&self) -> Result<WindowToken, RunaError>;
    async fn restore(&self, token: &WindowToken) -> Result<(), RunaError>;
    /// Position écran du caret / sélection si accessible ; `None` sinon.
    async fn capture_caret(&self) -> Result<Option<ScreenPoint>, RunaError>;
    /// Indique si le jeton de fenêtre cible est toujours valide et présent.
    async fn is_valid(&self, token: &WindowToken) -> bool {
        !matches!(token, WindowToken::Unknown)
    }
    /// Vérifie si la fenêtre cible est actuellement au premier plan.
    async fn is_foreground(&self, token: &WindowToken) -> bool {
        self.is_valid(token).await
    }
}
