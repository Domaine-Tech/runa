# ADR-0004 — Packaging RPM Linux, Auto-Updater hors AppImage & UX Wayland/evdev

- **Date / Statut** : 2026-12-14 · Accepted
- **Contexte** :
  1. Sur Fedora (GNOME Wayland), les releases GitHub ne fournissaient que `.deb` et `AppImage`, forçant une extraction manuelle hors `dnf`/`rpm`.
  2. `tauri-plugin-updater` ne supporte l'auto-installation en place sous Linux que pour les builds `AppImage` (`APPIMAGE` défini) ; sur une installation système (`.rpm`/`.deb`/`/usr/bin`), le bouton « Installer et redémarrer » échouait sans explication actionnable.
  3. Sous GNOME Wayland (Mutter sans `wlr-data-control`), l'option `linux_evdev_opt_in` et le raccourci portail `linux_portal_shortcut` n'étaient pas exposés dans l'UI, obligeant une édition manuelle de `config.toml`, et `portal.rs` ne conservait pas la `Session` XDG `GlobalShortcuts` dans la tâche d'écoute.
- **Décision** :
  1. **Bundle RPM natif** : Ajouter `"rpm"` aux cibles `bundle.targets` de `tauri.conf.json` et `--bundles deb,rpm,appimage` (avec paquet `rpm` / `rpmbuild`) dans `.github/workflows/release.yml`.
  2. **Updater Linux conscient du mode d'installation** : Étendre `UpdateStatus::Available` avec `auto_install_supported: bool` et `manual_install_hint: Option<String>`. Hors `AppImage` sur Linux, pointer `release_url` vers `releases/tag/v{version}`, désactiver le bouton d'auto-installation (remplacé par un guidage `dnf`/`apt` + copie du lien), et bloquer `install_update_inner` proprement sans téléchargement inutile.
  3. **Réglages & diagnostic Linux Wayland dans l'UI** : Étendre `TriggerRuntimeInfo` avec `linux_info: Option<LinuxTriggerInfo>` (`session_type`, `has_data_control`, `evdev_opt_in`, `evdev_accessible`, `portal_shortcut`, `input_group_command`). Ajouter la commande IPC `set_linux_trigger_options` avec redémarrage à chaud du `TriggerEngine` et guidage en 1 clic (`sudo usermod -aG input $USER`) dans `AppearanceMenu.svelte` (onglet Système, Linux uniquement).
  4. **Cycle de vie portail `GlobalShortcuts`** : Conserver la `Session` `ashpd` vivante dans la tâche `listen_activated` et la fermer proprement via `session.close().await` à l'arrêt.
- **Conséquences** : Installation et mise à jour propres sur Fedora via `.rpm`, fin des échecs silencieux/opaques de l'updater Linux hors AppImage, configuration `evdev` / portail 100 % pilotable depuis l'UI tout en maintenant l'opt-in strict et la confidentialité clavier.
