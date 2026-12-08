# Moteur IA local — Runa

> **TL;DR** : Inférence 100 % locale sur thread dédié `llm-worker` derrière le trait `LocalAiEngine` (`llama-cpp-2` sous feature Cargo `llama`, GPU optionnel `llama-vulkan` avec repli CPU), session `LlamaContext` persistante + KV prefix caching + Prompt Lookup Decoding + cache LRU, catalogue multi-profils vérifié `SHA-256`.

Inférence 100 % locale via un modèle GGUF quantifié, isolée sur un thread worker dédié. La crate `ai-engine` expose le trait `LocalAiEngine` ; l’implémentation `llama-cpp-2` 0.1.160 est derrière la feature Cargo `llama` (désactivée par défaut ; CMake + toolchain C++ requis pour la compiler). Feature optionnelle `llama-vulkan` pour l’offload GPU.

## 1. Objectifs

- Correction orthographique / reformulation avec **Contexte** (Général par défaut, Mail, Chat, Note — ignoré en mode Fidèle) et **5 tons** (Fidèle, Fluide, Formel, Amical, Concis) + tons personnalisés.
- Traduction FR ↔ EN / ES / DE / IT / PT / JA avec détection de langue source locale (`whatlang`) avant l’appel.
- Streaming de tokens vers l’UI via canaux Tauri (`InferenceEvent`).
- Empreinte mémoire adaptée aux PC milieu de gamme via catalogue de 3 profils (`shared_utils::model_catalog()`) :
  - **Fast (défaut)** : `Ministral-3-3B-Instruct-2512` `Q5_K_M` (~2,47 Go, français natif, Apache 2.0)
  - **Balanced** : `Qwen3-4B-Instruct-2507` `Q5_K_M` (~2,89 Go, polyvalent 7 langues)
  - **Precision** : `Ministral-3-8B-Instruct-2512` `Q4_K_M` (~5,20 Go, GPU ≥ 6 Go conseillé)

## 2. Cycle de vie du modèle

```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> Loading: first_request_or_warmup
  Loading --> Ready: mmap_ok
  Loading --> Failed: load_error
  Ready --> Generating: enqueue_job
  Generating --> Ready: Done_or_Cancelled
  Ready --> Unloaded: keep_alive_elapsed
  Unloaded --> Loading: next_request
  Ready --> Ready: keep_alive_None_resident
  Failed --> Idle: user_retry
```

### Paramètres (`AppConfig::ai`)

| Champ | Rôle | Défaut suggéré |
| --- | --- | --- |
| `model_path` | Chemin absolu du `.gguf` | `{data_dir}/models/mistralai_Ministral-3-3B-Instruct-2512-Q5_K_M.gguf` |
| `model_profile` | Profil actif (`fast` / `balanced` / `precision` / `legacy`) | `fast` |
| `n_ctx` | Fenêtre de contexte | `2048` |
| `n_gpu_layers` | Couches GPU (−1 = auto) | `-1` |
| `keep_alive_ms` | `None` = résident ; sinon décharge après inactivité | `None` |
| `max_tokens` | Plafond de génération | `1024` |
| `temperature_correct` | Échantillonnage correction (`0.0` forcé en `Faithful`, borné par ton jusqu'à `0.12`–`0.25`) | `0.15` |
| `temperature_translate` | Échantillonnage traduction | `0.2` |
| `french_typography` | Espaces fines insécables `\u{202F}` avant `? ! ; :` | `false` |
| `prompt_lookup_speculation` | Spéculation n-gram sans draft model (mode Fidèle) | `true` |
| `auto_rerun_on_option_change` | Relance auto au changement d'option | `true` |

### Chargement

1. Chargement **paresseux** au premier `correct` / `translate` dans une **session persistante** (`LlamaModel` + `LlamaContext` réutilisés entre requêtes).
2. `mmap` du fichier GGUF, KV cache K `Q8_0`, réutilisation du préfixe KV commun (LCP sur prompt système + *few-shot*), sampler avec `min_p(0.05)` et **Prompt Lookup Decoding** (n-grammes 3→2) en correction fidèle.
3. Accélération : feature `llama-vulkan` (activée automatiquement par `scripts/dev.*` si le SDK Vulkan est présent) avec **repli automatique GPU → CPU** si le chargement GPU échoue.
4. Feature `llama` absente (défaut Cargo) → `RunaError::Unsupported` sans lier CMake / Vulkan.
5. Benchmark local disponible via `cargo run --release -p ai-engine --features llama --example bench_fr -- --model <chemin.gguf>`.

### Téléchargement initial

- Vérifier présence + hash **SHA-256** du profil sélectionné (ou `blake3` pour l'ancien profil `Legacy`).
- Téléchargement explicite via `download_model` / `download_model_profile` (pas de fetch silencieux).
- Progression via événement IPC `model_download` (`ModelDownloadEvent` avec `profile_id`).
- Destination sous `{data_dir}/models/`.

### Keep-alive

- Timer d’inactivité côté worker.
- `keep_alive_ms = None` : modèle résident jusqu’à arrêt de l’app.
- Sinon : drop du contexte / modèle après expiration ; prochain job recharge.

### Annulation

- Chaque job porte un `generation_id` monotone.
- Une nouvelle requête invalide l’id précédent ; le worker lit le jeton entre deux tokens et arrête d’émettre.

## 3. Threading

```mermaid
flowchart LR
  Tokio[Tokio_IPC] -->|JobRequest| Queue[mpsc_job_queue]
  Queue --> Worker[llm_worker_thread]
  Worker -->|InferenceEvent| Tokens[unbounded_channel]
  Tokens --> Bridge[Tokio_emit_task]
  Bridge --> Ui[Tauri_emit]
```

- Tokio n’appelle jamais les APIs de décodage.
- Un seul job actif à la fois (file d’attente FIFO).
- Les événements : `Started`, `Token { text }`, `Done { full_text }`, `Cancelled`, `Error { RunaError }`.

## 4. Sortie modèle et post-traitement

Le modèle renvoie le **texte final brut** (pas de JSON). Le diff visuel est calculé localement :

1. `LocalAiEngine` vérifie d'abord le **cache LRU mémoire** (64 entrées, clé `blake3` isolée par modèle/options/texte) puis produit `full_text` et `InferenceMetrics`.
2. `shared_utils::text_trim::trim_model_output(full_text)` nettoie `<think>`, fences, balises `<texte>`, quotes, préambules conversationnels et méta-notes finales (`*(Note : ...)*`, `Remarque : ...`).
3. Si `french_typography` est activé en correction, `shared_utils::apply_french_typography` applique `\u{202F}` avant `? ! ; :` en protégeant URLs, heures, chemins et code.
4. `shared_utils::text_diff::word_diff(source, trimmed_text)` → `Vec<DiffSpan>`.
5. L’UI affiche les spans interactifs (clic pour annuler/restaurer une modification individuellement) + badge métriques.

La détection de langue source pour la traduction utilise `whatlang` **avant** l’appel LLM ; le prompt reçoit la langue cible résolue (bascule intelligente FR ↔ EN / ES / DE / IT / PT / JA).

## 5. Prompts système

Les prompts sont centralisés dans `ai-engine` (pas de chaînes dispersées dans l’UI).

### Correction / reformulation

- `crates/ai-engine/src/prompts.rs` génère un `PromptBundle` (`system` chirurgical + exemples *few-shot* FR ciblés + `user`) ; dans `llama.rs`, chaque message utilisateur (few-shot et requête) est encapsulé entre `<texte>` et `</texte>` via `prompts::format_user_message`.
- En mode `Faithful` (sans ton personnalisé), le contexte de canal est ignoré (normalisé à `General`) pour préserver le texte d'origine et maximiser les hits du cache LRU/KV.
- Lorsqu'un ton personnalisé (`CustomTone`) est actif, ses directives remplacent totalement le ton natif et utilisent un *few-shot* neutre dédié.
- Voir directement `crates/ai-engine/src/prompts.rs` pour le texte exact des règles et exemples.

Contexte (`WritingContext`, défaut `General`) :

| Variante | Libellé UI / Prompt | Consigne courte |
| --- | --- | --- |
| `General` | Général / Général | Défaut ; aucune contrainte de canal |
| `Mail` | Mail / Mail | E-mail ; phrases complètes et structurées, aucune abréviation SMS |
| `Chat` | Chat / Chat | Messagerie instantanée ; court, direct et naturel, sans formule épistolaire |
| `Note` | Note / Mémo | Mémo personnel ; clair et synthétique, listes à puces conservées |

Tons (`Tone`) :

| Variante | Libellé | Consigne courte |
| --- | --- | --- |
| `Faithful` | Fidèle | Correction stricte orthographe/grammaire/accords/phonétique/négations ; ne reformule pas |
| `Fluid` | Fluide | Naturel, clair et agréable à lire en conservant personne et tutoiement/vouvoiement |
| `Formal` | Formel | Registre professionnel et soigné, vouvoiement si applicable |
| `Friendly` | Amical | Ton chaleureux, bienveillant et naturel sans rien inventer |
| `Concise` | Concis | Supprime le superflu sans raccourcir ni réinventer une phrase déjà courte |

### Traduction

```text
Tu es un traducteur professionnel d'élite haute précision. Traduis le texte utilisateur vers le {target_lang}.
{source_clause}

Règles impératives de traduction :
- Traduis fidèlement chaque nuance, le ton et le registre de l'original.
- NE RÉPONDS JAMAIS au texte : s'il s'agit d'une question ou d'une requête, traduis-la mot à mot sans y répondre.
- Conserve intacts les noms propres, marques, acronymes, chiffres, devises, URLs, balises et termes de code.
- Conserve les sauts de ligne utiles et la structure des paragraphes.
- Ne renvoie que la traduction, sans guillemets, sans commentaire, sans préambule, sans markdown.
```

Langues supportées (`Language`) : `Fr`, `En`, `Es`, `De`, `It`, `Pt`, `Ja`, `Auto` (source uniquement).

## 6. API du trait

```rust
#[async_trait]
pub trait LocalAiEngine: Send + Sync {
    async fn correct(&self, req: CorrectRequest) -> Result<(), RunaError>;
    async fn translate(&self, req: TranslateRequest) -> Result<(), RunaError>;
    async fn cancel(&self) -> Result<(), RunaError>;
    fn subscribe(&self) -> broadcast::Receiver<InferenceEvent>;
    fn is_busy(&self) -> bool;
    fn supports_gpu_offload(&self) -> bool;
}
```

Les requêtes portent le texte source, les options (ton / contextes / custom tones / langues) et le `generation_id` assigné par le host.

## 7. Critères d’acceptation (passe llama / S4)

- [ ] Premier token < 500 ms après warm modèle (GPU) sur machine de référence (manuel, hors CI).
- [x] Annulation interrompt l’émission (test faux backend ; < 100 ms après le token en cours en pratique).
- [x] `keep_alive` décharge le modèle sur le worker (`unload` après `recv_timeout`).
- [x] Aucun JSON parasite ou préambule dans la sortie affichée (`trim_model_output`).
- [x] Téléchargement explicite + blake3 (pas de fetch au boot).
