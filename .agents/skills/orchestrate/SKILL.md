---
name: orchestrate
description: Orchestrateur Agile Runa à 3 vitesses avec Artifacts Antigravity, handoffs compacts, coupe-circuits et reprise STATE.md.
---

# Orchestrateur Agile — Runa

Utilise les **Artifacts natifs Antigravity** (Task List / Implementation Plan / Walkthrough) et le niveau adapté à l'ampleur réelle. Détails : [references/levels.md](./references/levels.md).

## Sélection du niveau

- **Niveau 0 — Micro-Fix** (1 fichier, < 30 lignes, zéro impact IPC/API) : patch direct → check ciblé silencieux (`ai-check -Fast` ou `npm run check:ai`) → résumé 5 lignes.
- **Niveau 1 — Fast-Track** (bugfix / refactor < 4 fichiers) : `developer` → `qa-tester` → `devsecops-ci` (si push demandé).
- **Niveau 2 — Agile Complet** (feature, architecture, IPC `specta`, OS, sécurité) :
  1. **Cadrage** : vérifier le sprint actif dans `docs/product/SPRINTS.md` (hors-scope → `docs/product/BACKLOG.md` `BL-XXX`) + MAJ Artifact Task List.
  2. **Contrats** : `architect` (+ `ui-ux` si `.svelte`) écrit ADR (`docs/adr/`) et types `shared-types` / `specta` **avant** le code.
  3. **Implémentation** : `developer` par patchs chirurgicaux ; MAJ `docs/CODEBASE_MAP.md` si nouveau module public.
  4. **Handoff & Hygiène** : synthèse inter-agents `< 250 tokens` (`STATUS | CHANGED_FILES | RISKS | NEXT_ACTION`) + MAJ `.agents/STATE.md` (proposer reset conversation entre deux lots majeurs).
  5. **Revues sur Diff** : `reviewer` + `security-auditor` (veto bloquant) + vérif visuelle `ui-ux` si UI.
  6. **Qualité silencieuse** : `qa-tester` via `scripts/ai-check.*` / `npm run check:ai`.
  7. **CI & Release** : `devsecops-ci` (push uniquement si demandé, `gh run watch`, `gh run view --log-failed | tail -n 60`).
  8. **Rétrospective flash** : affiner 1 ligne de règle `glob` si une friction évitable a brûlé des tokens.

## Coupe-circuits stricts

- **Local** : max **2 tentatives** sur une même hypothèse qui échoue → changer d'approche ou escalader.
- **CI distante** : max **3 tentatives** → au-delà, arrêt immédiat, sauvegarde dans `.agents/STATE.md` et escalade utilisateur.
