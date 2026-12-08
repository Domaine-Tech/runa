# ADR-0003 — Prompts v2 : 5 tons équilibrés, contexte Général & encapsulation `<texte>`

- **Date / Statut** : 2026-12-08 · Accepted
- **Contexte** : Les prompts précédents mélangeaient le libellé `"contexte Note"` (qui induisait des notes parasites `*(Note : ...)*` sur modèles 3B–4B), ne protégeaient pas le texte utilisateur par des délimiteurs explicites, et manquaient d'exemples négatifs et d'un ton `Amical`.
- **Décision** :
  1. Étendre `shared-types::Tone` à 5 tons (`Faithful`, `Fluid`, `Formal`, `Friendly`, `Concise`) et `shared-types::WritingContext` à 4 contextes avec `General` par défaut (`General`, `Mail`, `Chat`, `Note` — étiqueté `"Mémo"` côté prompt pour éviter l'amorce `*(Note : ...)*`).
  2. Ignorer le contexte de canal en mode `Faithful` (partage de clé de cache LRU et préfixe KV) et isoler les tons personnalisés des instructions natives.
  3. Encapsuler toute entrée utilisateur (few-shot et requête) entre `<texte>...</texte>`, baisser `temperature_correct` par défaut à `0.15` (bornée par ton dans `worker.rs`), ajouter `LlamaSampler::min_p(0.05, 1)` et durcir `trim_model_output` (`strip_texte_tags`, `strip_trailing_meta_notes`).
- **Conséquences** : Élimination des inversions de négation, réponses conversationnelles et méta-notes en sortie ; UI claire avec contexte `Général` par défaut et désactivé visuellement en mode `Fidèle`.
