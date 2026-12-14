# Changelog — Runa

Format inspiré de [Keep a Changelog](https://keepachangelog.com/).  
Les versions suivent [ROADMAP.md](./ROADMAP.md).

## [Unreleased]

## [1.0.8] — 2026-12-14

### Added
- Mise à jour autonome en 1 clic sur Linux `.rpm` (Fedora) et `.deb` (Debian/Ubuntu) dans `apps/desktop/src-tauri/src/updater.rs` : téléchargement ciblé (`linux-<arch>-rpm` / `linux-<arch>-deb`), vérification cryptographique minisign par `tauri-plugin-updater`, installation graphique via Polkit (`pkexec dnf upgrade -y` / `pkexec apt-get install -y`, zéro commande terminal), nettoyage automatique du fichier temporaire et redémarrage propre

### Fixed
- Correction du repli `install_update_inner` qui utilisait `LinuxPackageKind::Generic` et `current_version` au lieu de détecter `RPM`/`DEB`

## [1.0.7] — 2026-12-14

### Added
- Coins arrondis style GNOME / libadwaita (`12px` + bordure fine) sur les fenêtres `main` et `popup` sous Linux via `tauri.linux.conf.json` (`transparent: true` spécifique Linux), avec aplatissement automatique lorsque la fenêtre principale est maximisée

### Fixed
- Vérification préalable de `libclang` dans `scripts/dev.sh` avec auto-détection de `LIBCLANG_PATH` et message de diagnostic clair (Fedora/Debian ou `--no-llama`) avant lancement de `bindgen`

## [1.0.6] — 2026-12-14

### Added
- Packaging `.rpm` natif pour Fedora dans les releases GitHub (`tauri.conf.json` + `.github/workflows/release.yml`, `BL-019`, `ADR-0004`)
- Section Linux dédiée dans **Paramètres → Système** (`BL-020`) : activation opt-in `evdev` (`Ctrl+C+C` sous GNOME Wayland), diagnostic automatique du groupe `input`, commande `sudo usermod -aG input $USER` copiable en 1 clic, édition du raccourci portail XDG `GlobalShortcuts` et redémarrage à chaud du `TriggerEngine` (`set_linux_trigger_options`)

### Changed
- Auto-updater Linux conscient du mode d'installation (`BL-019`) : détection `APPIMAGE` vs installation système `.rpm`/`.deb`, lien direct vers le tag de release et guidage `dnf upgrade` / `apt install` dans `UpdateBanner.svelte` et `AppearanceMenu.svelte`
- Mise à jour des dépendances Rust (`Tauri 2.13.1`, `tokio 1.54.2`, `serde 1.0.230`, `rustls 0.23.49`, `minisign-verify 0.3.2`) et frontend (`@tauri-apps/cli 2.13.1`, `Svelte 5.61.0`, `svelte-check 4.8.0`, `postcss 8.5.35`)

### Fixed
- Conservation et fermeture propre de la `Session` XDG `GlobalShortcuts` dans `crates/platform-engine/src/linux/portal.rs` avec vérification timeout de `bind_shortcuts().response()` (`BL-021`)


## [1.0.5] — 2026-12-08

### Added
- Nouveau ton natif **Amical** (`Tone::Friendly`) complétant les 5 tons (`Fidèle`, `Fluide`, `Formel`, `Amical`, `Concis`) et nouveau contexte **Général** par défaut (`WritingContext::General`) dans `ToneBar.svelte` (`BL-018`, `ADR-0003`)
- Infobulles descriptives sur les tons et contextes dans `ToneBar.svelte`, avec désactivation visuelle du contexte en mode `Fidèle`
- Auto-updater non-bloquant (`UpdaterHub`) : bannière dédiée (`UpdateBanner.svelte`) avec notes de version, barre de progression temps réel, pastille dans l'en-tête, vérifications/installations depuis Paramètres et arrêt propre du `TriggerEngine` avant redémarrage
- Diagnostic et réglage du déclencheur `Ctrl+C+C` dans Paramètres → **Système** (backend OS actif, cadence double-tap `300`/`400`/`550 ms` persistée à chaud)
- Feedback UX : toasts discrets de copie, état d'hydratation presse-papiers dans la popup, encarts d'erreur fermables, raccourci `Ctrl+C` copie résultat et `Échap` annule l'inférence avant fermeture

### Changed
- Refonte du système de prompts (`prompts.rs`, `llama.rs`, `worker.rs`) : encapsulation `<texte>...</texte>`, règles anti-inversion de négation / non-interaction / phonétique renforcées, séparation propre des tons personnalisés, contexte ignoré en mode `Fidèle` (partage de cache LRU/KV), libellé `"Mémo"` côté prompt pour `Note`, `temperature_correct` à `0.15` (bornée par ton) et ajout de `LlamaSampler::min_p(0.05, 1)`
- Fiabilisation multi-OS du remplacement de texte sélectionné (`apply_replacement`, `WindowFocus::is_foreground`, garde anti-collage aveugle) :
  - **Windows** : détection d'élévation UIPI (`TokenElevation`), scancodes matériels (`MapVirtualKeyW`), injection `SendInput` cadencée en 4 temps, restauration de focus en 2 passes préservant `WS_EX_TOPMOST` et jusqu'à 10 retries clipboard
  - **Linux X11** : identifiant de fenêtre exact (`WindowToken::Linux.window_id`), confirmation active de focus, résolution dynamique des keycodes (`GetKeyboardMapping`) et `Ctrl+Shift+V` automatique sur terminaux (`WM_CLASS`)
  - **Linux Wayland** : injection `ashpd` `RemoteDesktop` avec cache de session + `restore_token`, fallback `wtype` (wlroots) et repli presse-papiers
  - **macOS** : implémentation `pbpaste`/`pbcopy`, capture/restauration `frontmost` et collage `Cmd+V` via `System Events`
- Refonte du menu Paramètres (`AppearanceMenu.svelte`) en 3 onglets compacts (`Apparence`, `IA`, `Système`)
- Séparation et durcissement de la détection `Ctrl+C+C` par OS (`ADR-0002`) : Raw Input clavier `WM_INPUT` + corrélation `GetClipboardSequenceNumber` sous Windows ; séparation source d'impulsions vs I/O et filtrage anti-faux-positifs (Wayland `data-control`, `X11` pur sans gestionnaires clipboard, `evdev` avec modificateurs complets et repli CLI `wl-paste`/`wl-copy`/`xclip`)
- Garde-fous `SequenceDetector` (`min_interval_ms`, refroidissement `cooldown_ms = 500 ms`) et champ explicite `TriggerEvent.is_preview`
- Mise à jour des dépendances Rust (`Tauri 2.13`, `llama-cpp-2 0.1.161`, `zip 9.9`, correctifs `RUSTSEC`) et frontend (`Svelte 5.60`, `@tauri-apps 2.13`, `Vite 6.4`), avec nettoyage de `.cargo/audit.toml` (`0` vulnérabilité)

### Fixed
- Suppression des méta-notes parasites (`*(Note : ...)*`, `Remarque : ...`, `---`) et des balises `<texte>` éventuelles en sortie LLM via `trim_model_output` (`strip_trailing_meta_notes`, `strip_texte_tags`) tout en préservant les vrais textes commençant par `Note :`
- Correction de la couleur d'accent libre (`--runa-accent` en triplet RGB avec contraste automatique) et de l'application CSS de la police sélectionnée (`--runa-font-family`)
- Correction de la condition morte `Authenticode Sign Preparation` dans `.github/workflows/release.yml` et ajout explicite de `windows.installMode: "passive"` dans `tauri.conf.json`

## [1.0.4] — 2026-11-04

### Added
- Historique local (BL-001) : store local JSON opt-in (`HistoryConfig`, désactivé par défaut), onglet UI dédié (`HistoryPanel.svelte`) avec recherche, réutilisation et purge
- Langues étendues (BL-003) : support de l'italien (`It`), du portugais (`Pt`) et du japonais (`Ja`) avec détection automatique `whatlang`
- Mode inline (BL-004) : remplacement direct sans ouverture de popup (`inline_replace_mode`)
- Contrôle GPU (BL-005) : sélecteur de couches GPU allouées (`n_gpu_layers` : auto, CPU seul, 16 ou 32 couches)
- Tons personnalisés (BL-006) : création et gestion de styles sur mesure (`CustomTone`) injectés dans les prompts
- Tests mock OS (BL-007) : tests d'intégration automatisés du cycle de vie OS (`os_integration_mocks.rs`)
- Personnalisation avancée (BL-010) : sélecteur d'accent hexadécimal libre et choix typographique (système, sérif, mono)
- Injection Wayland (BL-011) : repli fluide d'injection portail clavier
- Caret Linux (BL-012) : sonde d'accessibilité AT-SPI2 pour le positionnement de la popup près de la sélection
- Sécurité & CI (BL-015, BL-016) : scan CodeQL automatique, génération SBOM CycloneDX, préparation signature Authenticode Windows (`docs/SECURITY_SIGNING.md`) et ignore `RUSTSEC-2026-0429`

### Changed
- Refactorisation des prompts de correction pour une fidélité et une concision optimales (BL-014)
- Centralisation IPC specta dans `bindings.ts` et suppression de `events.ts`

## [1.0.3] — 2026-10-25

### Added
- Identité visuelle : rune Ingwaz (ambre) — icônes app / tray / installateur + marque dans l’en-tête (fenêtre principale et popup)
- Modèle : téléchargement auto au premier lancement si absent ; barre UI masquée quand le GGUF est prêt

### Changed
- Icônes : source `icon.svg` ; assets AppX / brouillons candidats retirés

## [1.0.2] — 2026-10-25

## [1.0.1] — 2026-10-25

### Added
- CI job `security` : `cargo clippy`, `cargo audit`, `npm audit --audit-level=high`
- Release auto après CI verte sur push `main` (`workflow_run`) ; `workflow_dispatch` en secours
- Docs Pré-publish (COMMANDS) + Prompt 11/13 / RULES : maj deps manuelle avant publish
- `.cargo/audit.toml` : ignores temporaires advisories `zip` (transitif updater) — BL-016
- Lancement au démarrage OS par défaut (`tauri-plugin-autostart`) ; désactivable via Apparence → **Lancer au démarrage**
- Affichage de la version runtime (`vX.Y.Z`) à côté du titre Runa (popup + fenêtre principale)

### Changed
- Versioning release : collision → bump **patch** (`1.0.0` → `1.0.1`) ; MAJOR.MINOR = sprint / dev avant push
- Updater : dialogue au démarrage + confirmation si inférence en cours ; Release Linux (`LIBCLANG_PATH`) ; dépôt public pour MAJ clients
- Licence MIT à la racine (`LICENSE`)

### Notes


## [1.0.0] — 2026-10-25

### Added
- CI PR : `.github/workflows/ci.yml` (`cargo check` / `test` + `npm run check`, Win + Ubuntu ; job `llama` séparé)
- Release : `.github/workflows/release.yml` + `scripts/prepare_version.py` (bump patch si collision ; MAJOR.MINOR = sprint)
- Bundles GA : NSIS + `.deb` + AppImage (`--features llama`) ; GGUF hors installeur
- Auto-update : `tauri-plugin-updater` + `tauri-plugin-dialog` ; check au démarrage ; tray « Vérifier les mises à jour » avec confirmation
- README utilisateur (install, permissions, MAJ, SmartScreen / apt)
- Thème (S2.1 / 0.3.1) : tokens CSS `--runa-*`, presets mode / accent / densité, `UiConfig` + `set_ui_theme`, composants Svelte, menu apparence, actions popup Copier / Remplacer / Masquer
- Linux : chaîne clipboard `ext-data-control` → `wlr-data-control` → XFixes → evdev opt-in (`linux_evdev_opt_in`)
- Linux : portail `ashpd` GlobalShortcuts (défaut `CTRL+SHIFT+SPACE`, interdit Ctrl+C) → ouverture immédiate
- Linux : focus X11 (`_NET_ACTIVE_WINDOW` / PID) ; injection XTest Ctrl+V en session X11 pure ; Wayland → `InjectionFallback`
- Config : `linux_portal_shortcut` ; sélection backend pure testée (`linux_select`)
- Debounce clipboard partagé (`shared_utils::should_emit_impulse`) ; `ClipboardImpulse.immediate`

### Changed
- `create_platform_stack(&TriggerConfig)` — champs Linux lus au boot
- Linux : portail GlobalShortcuts démarre même sans data-control / X11 ; bind ashpd attendu avant `Ok` ; evdev remonte `PlatformPermission` via canal ready ; restore focus X11 via `_NET_CLIENT_LIST`
- Docs produit / COMMANDS : politique release, secrets updater, mesure `show_ms` (&lt; 50 ms), invariant logs PII
- Perf trigger : preview `TriggerEvent` immédiat + `show()` Rust avant lecture clipboard ; hydration en second événement ; horodatages `capture_ms` / `show_ms` / `clipboard_ready_ms` (sans PII)
- Perf : `show()` / focus uniquement sur la preview ; caret capturé après l'émission preview (hors chemin critique)
- Sécurité : CSP locale stricte ; `devCsp` pour localhost:1420 (retiré du CSP release) ; retrait `tauri-plugin-shell` / `shell:allow-open` ; suppression commande `remember_origin` (origine = bridge uniquement)
- Sécurité : timeout download GGUF 45 min ; evdev n'ouvre que les devices `EV_KEY` ; message stub `-NoLlama` (plus `-Llama`)
- Logs injection : motif OS en `debug` seulement (S5-6)
- Scripts `dev.ps1` / `dev.sh` : feature `llama` **par défaut** ; opt-out via `-NoLlama` / `--no-llama` (npm : `dev:app` + llama, `dev:no-llama` stub)

### Tests
- Unitaires : `language_detect`, `resolve_translate_target`, `text_diff` Delete/equal, bords `SequenceDetector`, serde `RunaError` (tous les kinds), prompts sans markdown, worker cancel précoce / `UnsupportedBackend`
- Mocks trigger : focus avant preview, impulsions contenu identique ; smokes clipboard Windows en `#[ignore]` (hors CI)

### Notes
- S5 GA clôturé : Win + Linux ; macOS → S6 ; Authenticode → BL-015
- S3-5 (tests manuels Fedora) peut rester ouvert ; pas de tag rétroactif `v0.4.0`
- Première publication GitHub : Actions → Release → `workflow_dispatch` (secrets `TAURI_SIGNING_*` requis)

## [0.5.0] — 2026-10-25

### Added
- Feature Cargo `llama` (`llama-cpp-2` 0.1.160) + `llama-vulkan` optionnelle ; streaming tokens → `inference`
- `trim_model_output` ; keep-alive / annulation atomique sur `llm-worker`
- Téléchargement explicite GGUF Qwen2.5-3B Q4_K_M + vérif blake3 ; commande `download_model` + UI fenêtre principale
- Bouton Annuler pendant le streaming
- Axes reformulation Contexte (Mail / Chat / Note) + Ton (prompts enrichis) — BL-014
- `AiConfig.keep_alive_ms` : `#[serde(default)]` pour configs TOML sans la clé

### Changed
- Worker IA : file `std::sync::mpsc` + config `AiConfig` partagée (`parking_lot`)

### Notes
- S4 clôturé : inférence réelle validée (correction / traduction / cancel) sous Windows ; feature Cargo `llama` **off** par défaut (`default = []`, CMake + MSVC / LLVM requis) ; scripts `dev.ps1` / `dev.sh` et npm `dev:app` activent `llama` (opt-out `-NoLlama` / `--no-llama` / `dev:no-llama`)
- Critère « premier token &lt; 500 ms GPU » reste manuel hors CI (`AI_ENGINE.md`)

## [0.3.0] — 2026-10-24

### Added
- `WindowsFocus::restore` : `AttachThreadInput` + `SetForegroundWindow`
- `WindowsInjector` : `SendInput` Ctrl+V (VK virtuels, AZERTY OK)
- `ClipboardWatcher::write_text` + suppression d’impulsions internes (~100 ms)
- Capture caret (`GetGUIThreadInfo`) → position popup près de la sélection
- Fenêtre Tauri `main` (décorée, taskbar) ; tray ouvre `main`, `Ctrl+C+C` ouvre `popup`
- UI : diff mot-à-mot, bascule langues FR/EN/ES/DE/Auto, bouton Copier
- Repli `InjectionFallback` remonte à l’UI si focus / paste refuse
- Commandes `copy_text`, `has_replace_origin` ; `correct`/`translate` renvoient `generation_id`

### Notes
- S2 clôturé : replace + dual UI sur Windows
- Inférence `llama` toujours stub (S4)

## [0.2.0] — 2026-10-24

### Added
- Listener clipboard Windows : thread `win-clipboard`, fenêtre `HWND_MESSAGE`, `AddClipboardFormatListener`
- Debounce 40 ms des `WM_CLIPBOARDUPDATE` (double notif / `EmptyClipboard`+`Set`)
- Capture `GetForegroundWindow` → `WindowToken::Windows` avant `show()` de la popup
- Arrêt propre du `TriggerEngine` sur `RunEvent::Exit`
- Smoke tests auto (contenu différent + identique via `SetClipboardData`)
- Retry lecture clipboard après `TriggerFired` ; export specta BigInt → Number
- Masquer au clic extérieur ; UI popup opaque ; `dev.ps1` nettoie port 1420

### Notes
- S1 clôturé : double Ctrl+C OK sur Windows
- Injection / restauration de focus / fenêtre principale → 0.3.0 (S2)
- macOS / Linux / feature `llama` toujours stubs (S4)

## [0.1.0] — 2026-10-24

### Added
- Workspace Cargo : `shared-types`, `shared-utils`, `platform-engine`, `ai-engine`
- Shell Tauri v2 + Svelte 5 + Tailwind (popup frameless préchargée)
- System tray + commandes IPC specta
- Docs techniques : architecture, OS, AI engine, coding standards, commandes
- Scripts `scripts/dev.ps1` et `scripts/dev.sh` (watch + relance)

### Notes
- Adapters OS et backend `llama` en stubs `Unsupported` (volontaire)
