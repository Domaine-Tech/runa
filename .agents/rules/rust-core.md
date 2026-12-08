---
trigger: glob
globs: crates/**/*.rs,apps/desktop/src-tauri/**/*.rs,**/Cargo.toml
---

# Règles Rust & Architecture — Runa

- **Hexagonale stricte** : types uniquement dans `crates/shared-types` ; utils uniquement dans `crates/shared-utils` ; ports OS dans `crates/platform-engine` ; IA dans `crates/ai-engine` ; composition root unique dans `apps/desktop/src-tauri`.
- **Erreurs & Traits** : `RunaError` seul (`thiserror` + `specta::Type`) ; `.unwrap()` / `.expect()` interdits hors `#[cfg(test)]` ; pas de `panic!` de flux ; traits PascalCase sans suffixe `Trait`.
- **Concurrence** : Tokio pour IPC/timers/portails uniquement ; décodage LLM exclusivement sur le thread `llm-worker` ; capturer le focus avant `show()` de la popup.
- **Logs PII** : `tracing` uniquement ; jamais de contenu presse-papiers ou texte utilisateur en niveau `info` (`text_len` / timings OK).
- **Vérification** : `.\scripts\ai-check.ps1 -NoFrontend` ou `cargo check --workspace --locked` ; feature `llama` off par défaut (CMake + LLVM requis si activée).
- **Références à la demande** : `docs/ARCHITECTURE.md`, `docs/CODING_STANDARDS.md`, `docs/AI_ENGINE.md`.
