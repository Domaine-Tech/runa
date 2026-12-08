use serde::{Deserialize, Serialize};
use specta::Type;

use crate::history::HistoryConfig;
use crate::model_download::ModelProfileId;

fn default_launch_at_login() -> bool {
    true
}

fn default_true() -> bool {
    true
}

/// Ton ou snippet personnalisé défini par l'utilisateur (BL-006).
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct CustomTone {
    pub id: String,
    pub label: String,
    pub prompt_instructions: String,
}

/// Configuration applicative (chargée depuis TOML via `shared-utils`).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AppConfig {
    pub trigger: TriggerConfig,
    pub ai: AiConfig,
    pub ui: UiConfig,
    /// Lancer Runa au démarrage de la session OS (défaut : oui).
    #[serde(default = "default_launch_at_login")]
    pub launch_at_login: bool,
    /// Configuration de l'historique local (BL-001).
    #[serde(default)]
    pub history: HistoryConfig,
}

fn default_linux_portal_shortcut() -> String {
    "CTRL+SHIFT+SPACE".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct TriggerConfig {
    /// Fenêtre maximale entre deux impulsions (ms).
    pub sequence_window_ms: u64,
    /// Nombre d'impulsions requises.
    pub required_hits: u8,
    /// Polling macOS changeCount (ms).
    pub macos_poll_ms: u64,
    /// Active le fallback evdev sur Linux (opt-in).
    pub linux_evdev_opt_in: bool,
    /// Raccourci alternatif ashpd GlobalShortcuts (≠ Ctrl+C).
    #[serde(default = "default_linux_portal_shortcut")]
    pub linux_portal_shortcut: String,
    /// Mode correction inline sans popup (BL-004).
    #[serde(default)]
    pub inline_replace_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AiConfig {
    pub model_path: String,
    pub n_ctx: u32,
    /// −1 = auto GPU layers, 0 = CPU seul, >0 = couches explicites.
    pub n_gpu_layers: i32,
    /// `None` = modèle résident. `#[serde(default)]` : configs TOML
    /// sans la clé (toml 0.8 omet `None` à l’écriture) restent valides.
    #[serde(default)]
    pub keep_alive_ms: Option<u64>,
    pub max_tokens: u32,
    pub temperature_correct: f32,
    pub temperature_translate: f32,
    /// Tons personnalisés définis par l'utilisateur (BL-006).
    #[serde(default)]
    pub custom_tones: Vec<CustomTone>,
    /// Profil de modèle actif (BL-017).
    #[serde(default)]
    pub model_profile: ModelProfileId,
    /// Espaces fines insécables françaises avant ? ! ; : en correction (BL-017).
    #[serde(default)]
    pub french_typography: bool,
    /// Spéculation n-gram (Prompt Lookup Decoding) en correction fidèle (BL-017).
    #[serde(default = "default_true")]
    pub prompt_lookup_speculation: bool,
    /// Relance automatique au changement d'option (BL-017).
    #[serde(default = "default_true")]
    pub auto_rerun_on_option_change: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            model_path: String::new(),
            n_ctx: 2048,
            n_gpu_layers: -1,
            keep_alive_ms: None,
            max_tokens: 1024,
            temperature_correct: 0.15,
            temperature_translate: 0.2,
            custom_tones: Vec::new(),
            model_profile: ModelProfileId::Fast,
            french_typography: false,
            prompt_lookup_speculation: true,
            auto_rerun_on_option_change: true,
        }
    }
}

/// Mode d'apparence (clair / sombre / système).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    System,
    #[default]
    Dark,
    Light,
}

/// Accent de marque (presets, pas de couleur libre).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccentPreset {
    #[default]
    Indigo,
    Slate,
    Emerald,
    Amber,
    Custom,
}

/// Densité de l'UI (la popup force toujours `compact` côté front).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiDensity {
    Compact,
    #[default]
    Comfortable,
}

/// `#[serde(default)]` au niveau struct : configs TOML sans les clés thème
/// restent valides (remplies via `Default`) ; specta exporte des champs requis.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct UiConfig {
    pub popup_width: u32,
    pub popup_height: u32,
    pub theme_mode: ThemeMode,
    pub accent: AccentPreset,
    pub density: UiDensity,
    /// Teinte d'accent libre au format hex (ex. "#6366f1") si accent == Custom (BL-010).
    pub custom_accent_hex: Option<String>,
    /// Police d'écriture (sans, serif, mono) (BL-010).
    pub font_family: Option<String>,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            popup_width: 420,
            popup_height: 360,
            theme_mode: ThemeMode::Dark,
            accent: AccentPreset::Indigo,
            density: UiDensity::Comfortable,
            custom_accent_hex: None,
            font_family: None,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            trigger: TriggerConfig {
                sequence_window_ms: 400,
                required_hits: 2,
                macos_poll_ms: 75,
                linux_evdev_opt_in: false,
                linux_portal_shortcut: default_linux_portal_shortcut(),
                inline_replace_mode: false,
            },
            ai: AiConfig::default(),
            ui: UiConfig::default(),
            launch_at_login: true,
            history: HistoryConfig::default(),
        }
    }
}
