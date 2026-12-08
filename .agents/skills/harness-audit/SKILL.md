---
name: harness-audit
description: Mesure le budget tokens permanent, valide .agents/ et .aiignore, et détecte dérive, bloat ou reliquats IDE tiers.
---

# Audit FinOps & Hygiène du Harnais

Exécute l'audit déterministe hors-LLM avant d'éditer des règles :

```bash
bash .agents/skills/harness-audit/scripts/audit-tokens.sh --strict
```

## Ce que vérifie `check-harness.py`

1. **Budget permanent** : `AGENTS.md` (< 90 lignes) + règles `always_on` (`0` attendue pour Runa, max `1`), total `< 800 tokens`.
2. **Validité `.agents/`** : frontmatter YAML des règles (`trigger` valide), agents (`tier`), skills (`name`, `description` < 35 mots).
3. **Zéro reliquat IDE tiers** : absence de `.cursor`, `.cursorrules`, `.windsurfrules`, `CLAUDE.md`, `GEMINI.md`, `.continue`, `.github/copilot-instructions.md`, `.agents/workflows`.
4. **Bouclier `.aiignore`** : couvre lockfiles, `target/`, `node_modules/`, `gen/`, `*.gguf`, `.env*`, et signale tout fichier > 50 Ko non ignoré.
5. **Santé du code & cohérence** : fichiers sources > 400 lignes (alerte lecture par plages), `docs/CODEBASE_MAP.md` (< 120 lignes), alignement SemVer des 3 manifestes.

## Boucle d'amélioration sans inflation

- Tout nouveau garde-fou issu d'un bug **affine ou remplace** une règle `glob` ou un check existant ; ne jamais allonger `AGENTS.md`.
- Si `CODEBASE_MAP.md` dérive, régénérer : `python scripts/gen-codebase-map.py`.
