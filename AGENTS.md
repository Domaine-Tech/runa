# Runa — Agent Harness

> App bureau 100 % locale (tray + popup `Ctrl+C+C` + fenêtre principale) — correction, traduction, reformulation via LLM GGUF local. Zéro cloud d'inférence.

## Architecture hexagonale (stricte)

- `crates/shared-types`: DTO, events IPC (`specta::Type`), `RunaError`, config. Seul emplacement types domaine.
- `crates/shared-utils`: Helpers uniques (`SequenceDetector`, temps, hash, diff, logging, config).
- `crates/platform-engine`: Ports OS & adapters (`windows/`, `linux/`, `macos/`).
- `crates/ai-engine`: Trait `LocalAiEngine`, prompts, worker dédié (`llama-cpp-2` sous feature `llama`).
- `apps/desktop/src-tauri`: Composition root unique (injection, commandes IPC, `tauri-specta`).
- `apps/desktop/src`: UI Svelte 5 (runes) + Tailwind (`runa.*`) + `lib/bindings.ts`.

## Invariants critiques

- **Concurrence**: Tokio = IPC/timers/portails ; décodage LLM exclusivement sur thread `llm-worker`. Windows clipboard = pompe `GetMessage`. Capturer focus avant `show()`.
- **Types & Erreurs**: `RunaError` seul ; `.unwrap()`/`.expect()` interdits hors `#[cfg(test)]`. Traits sans suffixe `Trait`. Zéro `any` TS ; IPC via `lib/bindings.ts` seul.
- **Sécurité / Éthique**: Zéro exfiltration réseau ; `tracing::info!` sans texte utilisateur ; `evdev` opt-in + filtre `Ctrl+C` + zéro persistance frappes.
- **Édition & Langue**: Français si prompt en français. Diffs chirurgicaux. Hors-scope → `docs/product/BACKLOG.md` (`BL-XXX`).

## Commandes silencieuses & Dev

- Dev watch: `.\scripts\dev.ps1` / `./scripts/dev.sh` (`-NoLlama` / `--no-llama`).
- Vérif silencieuse (`OK (0 errors)`): `.\scripts\ai-check.ps1` / `./scripts/ai-check.sh` (`-Fast`, `-Clippy`).
- Frontend seul: `cd apps/desktop && npm run check:ai` (ou `typecheck:ai`, `build:ai`).
- Audit harnais: `bash .agents/skills/harness-audit/scripts/audit-tokens.sh --strict`.
- SemVer: `python scripts/prepare_version.py --dry-run --skip-gh --latest <version>`.

## Routage `.agents/` & Docs

| Besoin | Chemin |
| --- | --- |
| Carte du code (lire en 1er) | `docs/CODEBASE_MAP.md` |
| Règles (`glob` / `model_decision`) | `.agents/rules/` (`rust-core`, `frontend-svelte`, `os-platform`, `release-ci`, `product-agile`) |
| Sous-agents isolés | `.agents/agents/` (`architect`, `ui-ux`, `developer`, `reviewer`, `security-auditor`, `qa-tester`, `devsecops-ci`) |
| Skills paresseux | `.agents/skills/` (`orchestrate`, `harness-audit`, `svelte-code-writer`, `svelte-core-bestpractices`) |
| État session | `.agents/STATE.md` (hors git) |
| Produit & Prompts | `docs/product/{SPRINTS,BACKLOG,ROADMAP,CHANGELOG}.md`, `docs/ai/PROMPTS.md` |

## Garde-fous stricts

- Jamais lire, afficher ou commiter `.env*`, `*.key`, `*.gguf` ou secrets.
- Jamais `git commit`, `git push`, `--force` sur `main`/`master` ni commande destructrice (`rm -rf`, `DROP`) sans accord explicite.
- Module public ajouté/supprimé → `python scripts/gen-codebase-map.py`.
