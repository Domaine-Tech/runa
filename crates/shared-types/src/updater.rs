use serde::{Deserialize, Serialize};
use specta::Type;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate {
        current_version: String,
    },
    Available {
        current_version: String,
        version: String,
        notes: Option<String>,
        pub_date: Option<String>,
        release_url: String,
        /// `true` si l'installation automatique en place est supportée (Windows, macOS, Linux AppImage).
        #[serde(default = "default_true")]
        auto_install_supported: bool,
        /// Conseil de mise à jour manuelle lorsque `auto_install_supported == false`.
        #[serde(default)]
        manual_install_hint: Option<String>,
    },
    Downloading {
        version: String,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
    },
    Installing {
        version: String,
    },
    Error {
        message: String,
        release_url: String,
    },
}
