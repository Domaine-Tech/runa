# Codebase Map — Runa

> **TL;DR** : Index ultra-compact (< 120 lignes) pour localiser un module avant toute lecture. Régénérer via `python scripts/gen-codebase-map.py` après ajout/suppression de module public.

## Modules & Responsabilités

| Dossier | Rôle (1 ligne) | Entrées / Fichiers clés |
| --- | --- | --- |
| `crates/shared-types/src/` | DTO, events IPC (`specta::Type`), `RunaError`, config, modeles domaine | `config.rs`, `diff.rs`, `error.rs`, `events.rs`, `geometry.rs`, `history.rs`, `inference.rs`, `language.rs`, `lib.rs`, `model_download.rs`, `requests.rs`, `tone.rs`, `updater.rs`, `window.rs`, `writing_context.rs` |
| `crates/shared-utils/src/` | Helpers uniques : `SequenceDetector`, diff, hash blake3, langue, config, logs | `config.rs`, `hash.rs`, `history.rs`, `language_detect.rs`, `lib.rs`, `logging.rs`, `model.rs`, `sequence.rs`, `text_diff.rs`, `text_trim.rs`, `time.rs` |
| `crates/platform-engine/src/` | Ports OS (`ClipboardWatcher`, `WindowFocus`, `TextInjector`, `TriggerEngine`) + win/linux/macos | `clipboard.rs`, `focus.rs`, `injector.rs`, `lib.rs`, `linux/`, `linux_select.rs`, `macos/`, `trigger.rs`, `windows/` |
| `crates/ai-engine/src/` | Trait `LocalAiEngine`, prompts, worker LLM dedie (`llama-cpp-2` sous feature `llama`) | `cache.rs`, `engine.rs`, `lib.rs`, `llama.rs`, `prompts.rs`, `speculative_lookup.rs`, `worker.rs` |
| `apps/desktop/src-tauri/src/` | Composition root unique Tauri v2, commandes IPC, `tauri-specta`, updater, model download | `commands.rs`, `lib.rs`, `main.rs`, `model_download.rs`, `state.rs`, `updater.rs` |
| `apps/desktop/src/` | UI Svelte 5 (runes) + Tailwind (`runa.*` tokens) + `lib/bindings.ts` | `app.css`, `App.svelte`, `components/`, `lib/`, `main.ts`, `theme/`, `vite-env.d.ts` |
| `scripts/` | Dev watch (`dev.ps1`, `dev.sh`), checks silencieux (`ai-check.*`), release (`prepare_version.py`), map | `ai-check.ps1`, `ai-check.sh`, `dev.ps1`, `dev.sh`, `gen-codebase-map.py`, `prepare_version.py` |
| `docs/` | Architecture, OS, IA, standards, commandes, ADR (`docs/adr/`), produit (`docs/product/`) | `adr/`, `ai/`, `AI_ENGINE.md`, `ARCHITECTURE.md`, `CODEBASE_MAP.md`, `CODING_STANDARDS.md`, `COMMANDS.md`, `OS_COMPATIBILITY.md`, `product/`, `SECURITY_SIGNING.md` |
| `.agents/` | Harnais Antigravity : `rules/` (5), `agents/` (7), `skills/` (4), `STATE.md` (local) | `agents/`, `rules/`, `skills/`, `STATE.example.md`, `STATE.md` |

## Points d'entrée & Composants UI

- **Composants Svelte** (`apps/desktop/src/components/`): `ActionBar.svelte`, `AppearanceMenu.svelte`, `AppHeader.svelte`, `HistoryPanel.svelte`, `LanguageBar.svelte`, `ResultPanel.svelte`, `RunaMark.svelte`, `TabBar.svelte`, `ToneBar.svelte`, `UpdateBanner.svelte`, `WindowControls.svelte`
- **Lib TS** (`apps/desktop/src/lib/`): `bindings.ts`, `store.svelte.ts`, `theme.ts`
- **Adapters Linux** (`crates/platform-engine/src/linux/`): `caret_atspi.rs`, `evdev.rs`, `mod.rs`, `portal.rs`, `portal_inject.rs`, `probe.rs`, `session.rs`, `wayland.rs`, `x11.rs`
- **Adapters Windows** (`crates/platform-engine/src/windows/`): `clipboard.rs`, `focus.rs`, `injector.rs`, `mod.rs`
- **Produit & Sprints** (`docs/product/`): `BACKLOG.md`, `CHANGELOG.md`, `README.md`, `ROADMAP.md`, `SPRINTS.md`
- **CI / Workflows** (`.github/workflows/`): `ci.yml`, `codeql.yml`, `release.yml`

## Fichiers > 400 lignes (lire par plages `StartLine`/`EndLine`)

- `crates/ai-engine/src/llama.rs` (570 lignes)
- `crates/ai-engine/src/worker.rs` (859 lignes)
- `crates/platform-engine/src/linux/mod.rs` (560 lignes)
- `crates/platform-engine/src/linux/wayland.rs` (725 lignes)
- `crates/platform-engine/src/linux/x11.rs` (745 lignes)
- `crates/platform-engine/src/trigger.rs` (639 lignes)
- `crates/platform-engine/src/windows/clipboard.rs` (857 lignes)
- `crates/shared-utils/src/text_trim.rs` (550 lignes)
- `apps/desktop/src/App.svelte` (825 lignes)
- `apps/desktop/src/components/AppearanceMenu.svelte` (519 lignes)
- `apps/desktop/src/lib/bindings.ts` (525 lignes)
- `apps/desktop/src-tauri/src/commands.rs` (510 lignes)
- `apps/desktop/src-tauri/src/lib.rs` (494 lignes)
- `apps/desktop/src-tauri/src/updater.rs` (499 lignes)
