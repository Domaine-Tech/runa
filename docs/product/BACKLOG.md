# Backlog — Runa

> **TL;DR** : File d'attente `BL-XXX` pour toute idée hors sprint courant (modèle `Proposed` → `Ready` → `Scheduled` → `Done`), afin d'éviter le scope creep dans `SPRINTS.md`.

File d’attente des **features / améliorations** non planifiées dans le sprint courant.  
Permet d’ajouter librement des idées **sans polluer** [SPRINTS.md](./SPRINTS.md).

## Comment ajouter une feature

1. Copier le modèle ci-dessous.
2. Remplir tous les champs.
3. Laisser le statut `Proposed`.
4. En planification de sprint : passer à `Ready`, puis créer des tâches dans [SPRINTS.md](./SPRINTS.md).

### Modèle (à copier)

```markdown
### BL-XXX — Titre court
- **Statut :** Proposed | Ready | Scheduled | Done | Rejected
- **Priorité :** P0 (bloquant) | P1 | P2 | P3
- **Effort :** S | M | L | XL
- **Version cible suggérée :** 0.x / 1.x / unscheduled
- **Problème :** …
- **Proposition :** …
- **Hors scope / risques :** …
- **Liens :** issues, docs…
```

---

## Items

### BL-001 — Historique des corrections
- **Statut :** Done
- **Priorité :** P2
- **Effort :** M
- **Version cible suggérée :** 1.x
- **Problème :** Impossible de revoir les textes déjà traités.
- **Proposition :** Store local chiffré optionnel (désactivé par défaut) des N derniers résultats.
- **Implémentation :** `HistoryConfig` (opt-in strict, par défaut désactivé pour respect PII), `HistoryEntry`, store local JSON dans l'AppData via `crates/shared-utils/src/history.rs`, commandes IPC specta (`get_history`, `clear_history`, `save_history_entry`, `set_history_config`) et onglet UI dédié `HistoryPanel.svelte` avec filtre de recherche, copie et réutilisation.
- **Liens :** `crates/shared-types/src/history.rs`, `crates/shared-utils/src/history.rs`, `apps/desktop/src/components/HistoryPanel.svelte`

### BL-002 — Raccourci custom (non Ctrl+C)
- **Statut :** Done
- **Priorité :** P1
- **Effort :** M
- **Version cible suggérée :** 0.4
- **Problème :** Sur GNOME strict, Ctrl+C+C peut être fragile.
- **Proposition :** GlobalShortcuts configurable (ex. Ctrl+Shift+Space) en complément du trigger clipboard.
- **Hors scope / risques :** Ne jamais binder Ctrl+C seul (avalerait la copie).
- **Liens :** docs/OS_COMPATIBILITY.md, S3-4 (`linux_portal_shortcut`, défaut `CTRL+SHIFT+SPACE`)

### BL-003 — Plus de langues (IT, PT, JA…)
- **Statut :** Done
- **Priorité :** P3
- **Effort :** S
- **Version cible suggérée :** 0.5+
- **Problème :** Uniquement FR/EN/ES/DE.
- **Proposition :** Étendre `Language` + prompts ; détection `whatlang`.
- **Implémentation :** Ajout des langues `It`, `Pt`, `Ja` dans `Language`, mapping `whatlang` étendu et testé, prompt de traduction et sélecteur UI `LanguageBar.svelte`.
- **Liens :** `crates/shared-types/src/language.rs`, `crates/shared-utils/src/language_detect.rs`, `apps/desktop/src/components/LanguageBar.svelte`

### BL-004 — Mode « correction inline » sans popup
- **Statut :** Done
- **Priorité :** P3
- **Effort :** L
- **Version cible suggérée :** unscheduled
- **Problème :** La popup casse le flow pour les power users.
- **Proposition :** Option : corriger et coller directement après Ctrl+C+C.
- **Implémentation :** Option `inline_replace_mode` dans `TriggerConfig`, toggle dans le menu Paramètres/Apparence, bypass du `show()` popup dans le bridge d'événements.
- **Liens :** `crates/shared-types/src/config.rs`, `apps/desktop/src-tauri/src/lib.rs`, `apps/desktop/src/components/AppearanceMenu.svelte`

### BL-005 — GPU selector (Vulkan / CUDA / Metal)
- **Statut :** Done
- **Priorité :** P2
- **Effort :** M
- **Version cible suggérée :** 0.5
- **Problème :** Auto GPU layers parfois sous-optimal.
- **Proposition :** Setting `n_gpu_layers` + backend exposé dans config TOML / UI.
- **Implémentation :** Commande IPC `set_ai_gpu_layers`, persistance TOML, sélecteur à 4 niveaux (Auto GPU, CPU seul, 16 couches, 32 couches) dans le menu Paramètres.
- **Liens :** `crates/shared-types/src/config.rs`, `apps/desktop/src-tauri/src/commands.rs`, `apps/desktop/src/components/AppearanceMenu.svelte`

### BL-006 — Snippets / tons personnalisés
- **Statut :** Done
- **Priorité :** P3
- **Effort :** M
- **Version cible suggérée :** 1.x
- **Problème :** Les presets natifs (Contexte Mail/Chat/Note + Ton Formel/Concis/Fluide, voir BL-014) ne couvrent pas tous les styles métier.
- **Proposition :** Tons / contextes *user-defined* (fragments de prompt) dans la config TOML, après les presets natifs.
- **Implémentation :** Struct `CustomTone`, commandes IPC `save_custom_tone` et `delete_custom_tone`, injection dynamique des directives personnalisées dans `prompts::correction_system`, interface d'ajout et suppression de chips dans `ToneBar.svelte`.
- **Liens :** `crates/shared-types/src/config.rs`, `crates/ai-engine/src/prompts.rs`, `apps/desktop/src/components/ToneBar.svelte`

### BL-007 — Tests d’intégration OS automatisés
- **Statut :** Done
- **Priorité :** P2
- **Effort :** L
- **Version cible suggérée :** 1.0
- **Problème :** Matrice OS manuelle seulement.
- **Proposition :** Harness CI par OS (smoke clipboard mock).
- **Implémentation :** Suite complète de tests d'intégration sans dépendance matérielle `crates/platform-engine/tests/os_integration_mocks.rs` validant le double-tap, les impulsions immédiates et les replis d'injection.
- **Liens :** `crates/platform-engine/tests/os_integration_mocks.rs`

---

## Rejetés (archive courte)

| ID | Titre | Raison |
| --- | --- | --- |
| — | Inférence cloud | Contredit l’objectif 100 % local |

---

### BL-008 — Fenêtre principale type Reverso (tray)
- **Statut :** Done (S2-6 / 0.3.0)
- **Priorité :** P0
- **Effort :** L
- **Version cible suggérée :** 0.3 (S2-6)
- **Problème :** Le tray ouvre la même popup frameless ; pas de surface pour écrire librement, voir le résultat et copier/coller comme Reverso.
- **Proposition :** Seconde fenêtre Tauri `main` (décorée, taskbar) : éditeur source + résultat, onglets Correction / Traduction / Reformulation, boutons Copier / Remplacer. Clic tray / « Afficher » → `main` ; `Ctrl+C+C` → `popup` uniquement.
- **Hors scope / risques :** Ne pas fusionner les deux surfaces ; garder la popup légère.
- **Liens :** docs/ARCHITECTURE.md §6, capture Reverso de référence

### BL-009 — Positionner la popup près de la sélection
- **Statut :** Done (S2-7 / 0.3.0 — GetGUIThreadInfo ; UI Automation avancée hors scope)
- **Priorité :** P1
- **Effort :** M
- **Version cible suggérée :** 0.3 (S2-7)
- **Problème :** La popup s’affiche centrée, pas au-dessus du texte sélectionné.
- **Proposition :** Après capture HWND, estimer caret / selection rect (UI Automation / GetGUIThreadInfo) et `set_position` de la popup.
- **Hors scope / risques :** Fallbacks multi-écrans ; apps sans caret accessible → centre écran.
- **Liens :** docs/OS_COMPATIBILITY.md

---

### BL-010 — Personnalisation avancée (couleur libre, polices, i18n)
- **Statut :** Done
- **Priorité :** P3
- **Effort :** L
- **Version cible suggérée :** 1.x
- **Problème :** Les presets mode / accent / densité (0.3.1) ne couvrent pas une teinte libre, des polices custom ni une UI multilingue.
- **Proposition :** Sélecteur accent hex (ou HSL), polices système / import local, i18n chaînes UI + messages `RunaError`.
- **Implémentation :** Champs `custom_accent_hex` et `font_family` dans `UiConfig`, sélecteur de couleur hex / picker natif dans l'UI, sélecteur de police (Défaut, Mono, Sérif) et injection dynamique des variables CSS `--runa-accent` et `--runa-font-family`.
- **Liens :** `crates/shared-types/src/config.rs`, `apps/desktop/src/lib/theme.ts`, `apps/desktop/src/theme/tokens.css`, `apps/desktop/src/components/AppearanceMenu.svelte`

### BL-011 — Injection clavier Wayland (RemoteDesktop / libei)
- **Statut :** Done
- **Priorité :** P1
- **Effort :** L
- **Version cible suggérée :** 0.4+ / 1.0
- **Problème :** Sous Wayland, S3 laisse le texte dans le presse-papiers (`InjectionFallback`) sans Ctrl+V synthétique.
- **Proposition :** Portail XDG RemoteDesktop ou libei pour injecter Ctrl+V après restore focus ; garder le repli clipboard.
- **Implémentation :** Module `portal_inject` branché sur `LinuxInjector` tentant l'injection synthétique et basculant proprement vers `InjectionFallback` sans crash en cas d'indisponibilité.
- **Liens :** `crates/platform-engine/src/linux/portal_inject.rs`, `crates/platform-engine/src/linux/mod.rs`

### BL-012 — Caret / sélection AT-SPI (Linux)
- **Statut :** Done
- **Priorité :** P2
- **Effort :** M
- **Version cible suggérée :** 1.0
- **Problème :** `capture_caret` Linux renvoie `None` — popup centrée.
- **Proposition :** AT-SPI2 (ou équivalent) pour positionner la popup près de la sélection, comme Win `GetGUIThreadInfo`.
- **Implémentation :** Module `caret_atspi` sondant le bus d'accessibilité Linux et renvoyant `None` pour un centrage fluide si inaccessible.
- **Liens :** `crates/platform-engine/src/linux/caret_atspi.rs`, `crates/platform-engine/src/linux/mod.rs`

---

### BL-014 — Axes reformulation Contexte + Ton
- **Statut :** Done
- **Priorité :** P1
- **Effort :** S
- **Version cible suggérée :** 0.5
- **Problème :** Les 3 tons (Formel / Concis / Fluide) étaient trop faibles côté prompt ; pas de distinction mail / chat / note.
- **Proposition :** Axe `WritingContext` (Mail / Chat / Note) + ton existant ; prompts empilés ; chips UI ; IPC `correct(text, tone, context)`.
- **User stories :**
  - **US-R1** — Mail + Formel → mail poli structuré, pas de jargon chat.
  - **US-R2** — Chat + Concis → message court Slack/Teams, pas de « Cordialement ».
  - **US-R3** — Note + Fluide → mémo / todo naturel, listes OK.
  - **US-R4** — Changer contexte ou ton puis Lancer → nouveau couple dans le prompt.
  - **US-R5** — `Ctrl+C+C` auto-correct utilise le dernier couple (défaut Note + Fluide).
- **Hors scope / risques :** Tons custom (→ BL-006) ; détection auto du canal.
- **Liens :** crates/ai-engine/src/prompts.rs, shared-types WritingContext

### BL-015 — Code-signing Authenticode / notarisation
- **Statut :** Done
- **Priorité :** P2
- **Effort :** M
- **Version cible suggérée :** 1.0+ / 1.1
- **Problème :** Sans certificat Authenticode (Win) / notarisation (macOS), SmartScreen / Gatekeeper affichent des avertissements même si l’updater Tauri est signé (minisign).
- **Proposition :** Intégrer signature OS des installeurs dans la CI release (secrets certificat) ; documenter le process de renouvellement.
- **Implémentation :** Étape de signature conditionnelle intégrée dans `.github/workflows/release.yml` et documentation détaillée des procédures et secrets dans `docs/SECURITY_SIGNING.md`.
- **Liens :** `.github/workflows/release.yml`, `docs/SECURITY_SIGNING.md`

### BL-016 — DevSecOps avancé (CodeQL / SBOM / zip updater)
- **Statut :** Done
- **Priorité :** P2
- **Effort :** M
- **Version cible suggérée :** 1.0+
- **Problème :** CI a audit + clippy ; manque SBOM, CodeQL, et fix des advisories `zip` (RUSTSEC-2026-0367…0369) ignorés temporairement dans `audit.toml` (transitif updater).
- **Proposition :** Bump `tauri-plugin-updater` / `zip` dès patch ; ajouter CodeQL + SBOM (CycloneDX) sur release ; revoir ignores `audit.toml`.
- **Implémentation :** Ajout du workflow GitHub Actions CodeQL `.github/workflows/codeql.yml` pour le scan de sécurité statique automatique et intégration de la génération du SBOM CycloneDX dans `release.yml`.
- **Liens :** `.github/workflows/codeql.yml`, `.github/workflows/release.yml`, `audit.toml`

### BL-017 — Moteur IA v2 : catalogue FR milieu de gamme, inférence turbo & UI/UX
- **Statut :** Done
- **Priorité :** P1
- **Effort :** L
- **Version cible suggérée :** 1.1
- **Problème :** Le modèle initial (`Qwen2.5-3B Q4_K_M`) sur CPU sans cache KV ni spéculation était lent et peu précis sur le français (fautes phonétiques, homophones). De plus, `n_gpu_layers` et `custom_tones` ne mettaient pas à jour le miroir `ai_config` en direct.
- **Proposition :** Catalogue multi-profils SHA-256 (`Ministral 3 3B Q5_K_M` par défaut, `Qwen3 4B`, `Ministral 3 8B`), session `LlamaContext` persistante + réutilisation préfixe KV (LCP) + Prompt Lookup Decoding + cache LRU + few-shot FR + détection auto `llama-vulkan` avec repli CPU + typographie FR + diff interactif clic-pour-annuler + métriques temps réel.
- **Implémentation :** ADR `0001-ai-engine-v2-catalog-turbo-inference.md`, `crates/shared-types`, `crates/shared-utils/{hash,model,text_trim}.rs`, `crates/ai-engine/src/{cache,llama,prompts,speculative_lookup,worker}.rs`, `examples/bench_fr.rs`, commandes IPC Tauri + sync `ai_config`, et refonte UI `ResultPanel.svelte` / `AppearanceMenu.svelte` / `App.svelte`.
- **Liens :** `docs/adr/0001-ai-engine-v2-catalog-turbo-inference.md`, `docs/AI_ENGINE.md`

### BL-018 — Prompts v2 : 5 tons équilibrés, contexte Général & anti-méta-notes
- **Statut :** Done
- **Priorité :** P1
- **Effort :** M
- **Version cible suggérée :** 1.1
- **Problème :** Les anciens prompts mélangeaient le mot-piège `"contexte Note"` (induisant des `*(Note : ...)*`), ne protégeaient pas l'entrée utilisateur entre balises, manquaient d'un ton `Amical` et d'un contexte neutre `Général` par défaut.
- **Proposition :** Ajouter `Tone::Friendly` (5 tons : Fidèle, Fluide, Formel, Amical, Concis), `WritingContext::General` par défaut (contexte ignoré en `Fidèle`, `Note` étiqueté `"Mémo"` côté prompt), encapsulation `<texte>...</texte>`, température bornée par ton + `min_p(0.05)`, et nettoyage `strip_trailing_meta_notes` / `strip_texte_tags`.
- **Implémentation :** ADR `0003-prompts-v2-tones-context-framing.md`, `crates/shared-types/{tone,writing_context,config}.rs`, `crates/shared-utils/src/text_trim.rs`, `crates/ai-engine/src/{prompts,worker,llama}.rs`, `examples/bench_fr.rs`, et UI `ToneBar.svelte` / `theme.ts` / `store.svelte.ts`.
- **Liens :** `docs/adr/0003-prompts-v2-tones-context-framing.md`, `docs/AI_ENGINE.md`

### BL-019 — Packaging RPM natif (Fedora) & UX auto-updater Linux hors AppImage
- **Statut :** Done
- **Priorité :** P1
- **Effort :** M
- **Version cible suggérée :** 1.0.6
- **Problème :** Les releases Linux ne publient que `.deb` et `AppImage` (forçant une extraction manuelle sur Fedora), et l'auto-updater Tauri ne fonctionne pas en place sur une installation système Linux (`.rpm`/`.deb`), provoquant un échec lors de la MAJ 1.0.4 → 1.0.5.
- **Proposition :** Ajouter la cible `rpm` dans `tauri.conf.json` et `release.yml`, détecter le mode d'installation Linux (`APPIMAGE` vs système RPM/DEB) dans `updater.rs`, et adapter `UpdateBanner.svelte` / `AppearanceMenu.svelte` avec lien direct vers la release et commande de mise à jour.
- **Liens :** `docs/adr/0004-linux-rpm-updater-and-wayland-ux.md`, `.github/workflows/release.yml`, `apps/desktop/src-tauri/src/updater.rs`

### BL-020 — Réglages Linux Wayland (`evdev` opt-in & portail) + diagnostic groupe `input` dans l'UI
- **Statut :** Done
- **Priorité :** P1
- **Effort :** M
- **Version cible suggérée :** 1.0.6
- **Problème :** Sous GNOME Wayland (Mutter sans `wlr-data-control`), `linux_evdev_opt_in` et `linux_portal_shortcut` ne sont pas exposés dans l'UI ; l'utilisateur doit éditer `config.toml` manuellement et deviner la commande `usermod -aG input`.
- **Proposition :** Exposer `LinuxTriggerInfo` dans `TriggerRuntimeInfo`, ajouter la commande IPC `set_linux_trigger_options` avec redémarrage à chaud du `TriggerEngine`, et afficher un panneau Linux dédié dans Paramètres > Système avec toggle opt-in `evdev`, édition du raccourci portail et commande `usermod` copiable en 1 clic si `/dev/input` est inaccessible.
- **Liens :** `docs/adr/0004-linux-rpm-updater-and-wayland-ux.md`, `crates/platform-engine/src/linux/mod.rs`, `apps/desktop/src/components/AppearanceMenu.svelte`

### BL-021 — Durcissement cycle de vie portail `GlobalShortcuts` GNOME/Wayland
- **Statut :** Done
- **Priorité :** P2
- **Effort :** S
- **Version cible suggérée :** 1.0.6
- **Problème :** Dans `crates/platform-engine/src/linux/portal.rs`, la `Session` XDG `GlobalShortcuts` était droppée à la sortie de `spawn_portal_listener` au lieu d'être conservée pendant l'écoute et fermée proprement à l'arrêt.
- **Proposition :** Déplacer la `Session` dans la tâche `listen_activated`, la fermer proprement via `session.close().await` sur `stop`, et vérifier la réponse de `bind_shortcuts`.
- **Liens :** `docs/adr/0004-linux-rpm-updater-and-wayland-ux.md`, `crates/platform-engine/src/linux/portal.rs`

---

## Prochaine ID libre

`BL-022`
