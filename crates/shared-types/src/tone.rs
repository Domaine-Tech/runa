use serde::{Deserialize, Serialize};
use specta::Type;

/// Tons de reformulation pour l'onglet Correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    #[default]
    Faithful,
    Fluid,
    Formal,
    Friendly,
    Concise,
}

impl Tone {
    pub const fn as_prompt_label(self) -> &'static str {
        match self {
            Self::Faithful => "Fidèle",
            Self::Fluid => "Fluide",
            Self::Formal => "Formel",
            Self::Friendly => "Amical",
            Self::Concise => "Concis",
        }
    }
}
