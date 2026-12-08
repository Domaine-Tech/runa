# Niveaux d'orchestration — Référence

| Critère | Niveau 0 (Micro-Fix) | Niveau 1 (Fast-Track) | Niveau 2 (Agile Complet) |
| --- | --- | --- | --- |
| Portée | 1 fichier, < 30 lignes | < 4 fichiers, zéro contrat IPC/OS | Feature, IPC `specta`, OS, sécu, > 3 fichiers |
| ADR / Contrat | Non | Non | Obligatoire (`architect` avant `developer`) |
| Agents | Direct | `developer` → `qa-tester` | `architect` (+ `ui-ux`) → `developer` → `reviewer` + `security-auditor` → `qa-tester` → `devsecops-ci` |
| Docs produit | Aucune | `CHANGELOG.md` si notable | `SPRINTS.md` / `BACKLOG.md` / `CODEBASE_MAP.md` / `CHANGELOG.md` |
| Vérification | `ai-check -Fast` ou `check:ai` | `ai-check` | `ai-check -Clippy` + `audit-tokens.sh --strict` (+ Browser si UI) |
| Handoff / State | Résumé 5 lignes | Bloc `< 250 tok` | Bloc `< 250 tok` + `.agents/STATE.md` |
