---
trigger: glob
globs: .github/workflows/**,scripts/**,.cargo/audit.toml,apps/desktop/src-tauri/tauri.conf.json
---

# Règles Release, Versions & CI — Runa

- **Alignement SemVer obligatoire** : `Cargo.toml` (`workspace.package.version`), `apps/desktop/package.json`, `apps/desktop/src-tauri/tauri.conf.json` identiques, vérifiés par `python scripts/prepare_version.py --dry-run --skip-gh`.
- **Politique Release** : `MAJOR.MINOR` fixés avant push sur `main`. `release.yml` se déclenche après CI verte sur push `main` et bump automatiquement le patch si collision avec la dernière release.
- **Pré-publish** : `cargo audit`, `npm audit --audit-level=high`, `cargo clippy --workspace --locked`, réévaluation de `.cargo/audit.toml` (BL-016).
- **Secrets** : `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` uniquement dans GitHub Secrets ; jamais de `.key` ni `.gguf` dans git.
- **Harnais CI** : conserver le job `harness` vert (`check-harness.py --strict` + `gen-codebase-map.py --check`).
