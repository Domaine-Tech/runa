---
trigger: model_decision
description: Activer pour la planification de sprint, ajout au backlog, roadmap, changelog, gestion de version ou exécution de "fait prompt N".
---

# Règles Produit & Agile — Runa

- **Source unique produit** : `docs/product/` (`SPRINTS.md`, `BACKLOG.md`, `ROADMAP.md`, `CHANGELOG.md`). Ne pas créer de dossier `docs/agile/` parallèle.
- **Scope sprint** : exécuter le sprint actif dans `docs/product/SPRINTS.md` ; ne pas improviser S6 (macOS) ou des features non demandées.
- **Idées hors scope** : ajouter une entrée `BL-XXX` (`Statut: Proposed`) dans `docs/product/BACKLOG.md` selon son modèle existant.
- **Releases & Changelog** : mettre à jour `docs/product/CHANGELOG.md` et `ROADMAP.md` lors d'un jalon livré.
- **Prompts Mode Plan** : pour `fait prompt N` ou `réalise sprint SN`, consulter le bloc exact dans `docs/ai/PROMPTS.md`.
