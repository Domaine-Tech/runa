# ADR-0001 — Moteur IA v2 : catalogue multi-profils & inférence turbo locale

- **Date / Statut** : 2026-12-08 · Accepted
- **Contexte** : Le modèle initial (`Qwen2.5-3B-Instruct Q4_K_M`, CPU par défaut, recréation de `LlamaContext` à chaque requête, prompt sans few-shot ni cache KV) offrait une latence élevée et une orthographe française insuffisante sur fautes phonétiques et homophones.
- **Décision** :
  1. Passer à un catalogue de 3 profils GGUF vérifiés SHA-256 (`shared-types::ModelProfileId` : `Fast` = Ministral 3 3B Q5_K_M par défaut pour PC milieu de gamme, `Balanced` = Qwen3 4B Instruct 2507 Q5_K_M, `Precision` = Ministral 3 8B Q4_K_M ; `Legacy` conservé pour rétrocompatibilité).
  2. Conserver une session `LlamaContext` persistante sur `llm-worker` (`InferenceBackend::run_session`, zéro `unsafe`) avec réutilisation du préfixe KV (LCP sur prompt système + few-shot), quantification K-cache `Q8_0`, plafond `max_tokens` dynamique, spéculation n-gram sans modèle draft (`Prompt Lookup Decoding` en mode Fidèle) et cache LRU en mémoire (64 entrées).
  3. Activer `llama-vulkan` automatiquement dans `scripts/dev.*` si le SDK Vulkan est présent avec repli GPU → CPU automatique à l'exécution.
  4. Ajouter la typographie française optionnelle (`\u{202F}`), le diff interactif clic-pour-annuler et les métriques temps réel (`InferenceMetrics`).
- **Conséquences** : Démarrage au 1er appel et temps au 1er token fortement réduits ; qualité FR nettement améliorée tout en restant 100 % locale et compatible CPU/iGPU/dGPU ; `AiConfig` reste rétrocompatible via `#[serde(default)]`.
