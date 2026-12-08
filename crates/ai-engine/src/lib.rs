//! Abstraction du moteur IA local et worker de streaming.

pub mod cache;
pub mod engine;
pub mod prompts;
pub mod speculative_lookup;
pub mod worker;

#[cfg(feature = "llama")]
pub mod llama;

#[cfg(feature = "llama")]
pub use engine::create_llama_engine;
pub use engine::{LocalAiEngine, create_ai_engine};
pub use worker::{
    GenerateOutcome, GenerateParams, InferenceBackend, InferenceSession, SessionAction,
    UnsupportedBackend,
};
