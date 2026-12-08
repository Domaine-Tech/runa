---
trigger: glob
globs: crates/platform-engine/**/*.rs
---

# Règles OS & Plateformes — Runa

- **Détection `Ctrl+C+C`** : chaque OS émet des impulsions ; la détection (2 hits / 400 ms) passe obligatoirement par `shared_utils::SequenceDetector`.
- **Windows** : thread dédié avec fenêtre message-only (`HWND_MESSAGE`) + `AddClipboardFormatListener` + pompe `GetMessage`/`DispatchMessage` ; `GetForegroundWindow`/`SetForegroundWindow` + `SendInput`.
- **Linux (Wayland / X11)** : chaîne de sondes `data-control` → XFixes → portail / AT-SPI2 (`caret_atspi`, `portal_inject`).
- **Éthique `evdev`** : opt-in strict (`linux_evdev_opt_in`), filtre `Ctrl+C` uniquement, zéro persistance de frappes, aucun keylogger généraliste.
- **macOS (S6)** : différé — ne pas implémenter hors demande explicite ; mocks OS dans `crates/platform-engine/tests/os_integration_mocks.rs`.
- **Référence** : `docs/OS_COMPATIBILITY.md`.
