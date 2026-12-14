use async_trait::async_trait;
use shared_types::RunaError;
use shared_utils::InstantMillis;
use tokio::sync::mpsc;

/// Impulsion de changement presse-papiers / entrée clavier filtrée.
#[derive(Debug, Clone, Default)]
pub struct ClipboardImpulse {
    pub sequence_hint: Option<u64>,
    /// Si vrai : ouverture immédiate (raccourci portail), sans double-tap.
    pub immediate: bool,
    /// Horodatage exact de capture au niveau du watcher OS.
    pub at: Option<InstantMillis>,
    /// Si vrai : vérifier que le presse-papiers a été mis à jour et contient du texte.
    pub requires_clipboard_change: bool,
}

impl ClipboardImpulse {
    pub fn clipboard(sequence_hint: Option<u64>) -> Self {
        Self {
            sequence_hint,
            immediate: false,
            at: Some(InstantMillis::now()),
            requires_clipboard_change: false,
        }
    }

    pub fn keyboard_ctrl_c(sequence_hint: Option<u64>) -> Self {
        Self {
            sequence_hint,
            immediate: false,
            at: Some(InstantMillis::now()),
            requires_clipboard_change: true,
        }
    }

    pub fn immediate() -> Self {
        Self {
            sequence_hint: None,
            immediate: true,
            at: Some(InstantMillis::now()),
            requires_clipboard_change: false,
        }
    }
}

/// Port de surveillance du presse-papiers.
#[async_trait]
pub trait ClipboardWatcher: Send + Sync {
    /// Démarre l'écoute et envoie des impulsions sur le canal.
    async fn start(&self, tx: mpsc::Sender<ClipboardImpulse>) -> Result<(), RunaError>;

    async fn stop(&self) -> Result<(), RunaError>;

    /// Lecture du texte au moment du déclenchement uniquement.
    async fn read_text(&self) -> Result<String, RunaError>;

    /// Écriture du texte (remplacement / copier). Peut supprimer les impulsions internes.
    async fn write_text(&self, text: &str) -> Result<(), RunaError>;

    /// Libellé du backend actif pour diagnostic UI.
    fn backend_label(&self) -> String {
        "standard".into()
    }

    /// Indique si une fenêtre Runa est actuellement au premier plan.
    fn is_self_foreground(&self) -> bool {
        false
    }

    /// Intervalle minimal (ms) entre deux impulsions pour filtrer le rebond OS.
    fn min_interval_ms(&self) -> u64 {
        0
    }

    /// Délai minimal (ms) après un déclenchement avant d'accepter une nouvelle séquence.
    fn cooldown_ms(&self) -> u64 {
        500
    }

    /// Vérifie que le presse-papiers est prêt et contient du texte suite à la séquence.
    async fn verify_clipboard_ready(&self, _seq_before: Option<u64>) -> bool {
        true
    }

    /// Diagnostic Linux Wayland/X11 (`None` hors Linux).
    fn linux_trigger_info(&self) -> Option<shared_types::LinuxTriggerInfo> {
        None
    }

    /// Met à jour les options Linux (opt-in `evdev`, raccourci portail) avant redémarrage.
    fn update_linux_options(&self, _evdev_opt_in: bool, _portal_shortcut: String) {}
}
