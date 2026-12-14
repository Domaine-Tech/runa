# Compatibilité OS — Runa

> **TL;DR** : APIs natives de capture `Ctrl+C+C` (via `shared_utils::SequenceDetector` 2 hits / 400 ms), focus avant `show()`, et injection clavier : Windows (`HWND_MESSAGE` + `SendInput`), Linux Wayland/X11 (sondes `data-control`, portail, AT-SPI2, `evdev` opt-in), macOS différé S6.

Spécifications des APIs natives pour la détection `Ctrl+C+C`, le focus fenêtre et l’injection clavier. Chaque plateforme produit des **impulsions** ; le détecteur de séquence (2 hits / 400 ms) est unique dans `shared-utils::SequenceDetector`.

## 1. Vue d’ensemble

| Plateforme | Détection prioritaire | Fallback | Focus | Injection |
| --- | --- | --- | --- | --- |
| Windows 11 | Raw Input `WM_INPUT` (`VK_C`, `Ctrl` sans autres modificateurs) + `GetClipboardSequenceNumber` | `WM_CLIPBOARDUPDATE` filtré | `GetForegroundWindow` / `SetForegroundWindow` | `SendInput` (Ctrl+V) |
| macOS | Polling 75 ms `NSPasteboard.changeCount` | — | AX / NSWorkspace | `CGEvent` (Cmd+V) |
| Fedora 44 Wayland | Chaîne de sondes data-control | `evdev` opt-in (modificateurs filtrés), GlobalShortcuts, XFixes (X11 pur) | Portail / wlroots | Portail RemoteDesktop ou repli clipboard |

## 2. Windows 11

### Presse-papiers & Raw Input (`Ctrl+C+C`)

- Thread dédié avec pompe `GetMessage` / `DispatchMessage`.
- Créer une fenêtre message-only (`HWND_MESSAGE`) et enregistrer **Raw Input clavier** (`RegisterRawInputDevices` avec `RIDEV_INPUTSINK`) + `AddClipboardFormatListener(hwnd)`.
- Sur `WM_INPUT` :
  - Inspecter **uniquement** `VK_C` (transition up → down, anti auto-repeat), ignorer les touches injectées (`hDevice == NULL`), vérifier `Ctrl` actif sans `Shift`/`Alt`/`Win`, ignorer si une fenêtre Runa est au premier plan ou pendant la fenêtre de suppression interne (`350 ms` après écriture Runa).
  - Mémoriser `GetClipboardSequenceNumber()` à la 1ʳᵉ frappe et vérifier au déclenchement (`verify_clipboard_ready`) que le numéro de séquence a évolué (jusqu’à `120 ms` d’attente) et qu’un format texte (`CF_UNICODETEXT` / `CF_TEXT`) est présent (évite les faux positifs dans les terminaux ou sans sélection).
- Fallback `WM_CLIPBOARDUPDATE` (uniquement si Raw Input échoue) : coalesce `100 ms`, filtre `Ctrl` sans autres modificateurs, format texte, hors fenêtre Runa.
- Lire le texte (`OpenClipboard` / `GetClipboardData(CF_UNICODETEXT)`) **uniquement** au déclenchement `TriggerFired`.

### Focus et injection

- Avant `show()` : `GetForegroundWindow()` → `WindowToken::Windows { hwnd }`.
- Remplacement : `write_text` avec jusqu’à 10 retries (`20 ms`) contre les verrous clipboard temporaires ; masquer uniquement la fenêtre Runa réellement visible ; restore en deux passes (passe 1 douce sans altérer `WS_EX_TOPMOST`, passe 2 topmost sécurisée + polling actif jusqu’à 210 ms confirmant `is_root_foreground`) ; garde anti-collage aveugle si la fenêtre cible n’est plus au premier plan.
- Détection UIPI : vérification de l’élévation (`TokenElevation`) du processus cible ; si une fenêtre Administrateur est ciblée par Runa non élevé → `InjectionFallback` explicite sans tentative bloquante.
- Coller : `SendInput` cadencé en 4 temps (`Ctrl` down → 15 ms → `V` down → 15 ms → `V` up → 15 ms → `Ctrl` up) avec scancodes matériels (`MapVirtualKeyW`), attente du relâchement physique (`VK_RETURN`, `VK_LBUTTON`, `VK_CONTROL`, `VK_C`) et nettoyage des modificateurs résiduels. Échec → `InjectionFallback`, texte déjà dans le presse-papiers.
- Caret (S2) : `GetGUIThreadInfo` + `ClientToScreen(rcCaret)` pour positionner la popup ; sinon centre moniteur.

### Permissions

- Aucune elevation UAC pour le clipboard listener.
- Antivirus / Controlled Folder Access : documenter si le binaire est bloqué.

### Points de friction

- Deux `Ctrl+C` sur le **même** contenu peuvent ne pas incrémenter le sequence number sur certains chemins ; compter les `WM_CLIPBOARDUPDATE` reçues, pas uniquement le delta de numéro.
- Le HWND doit être capturé **avant** l’activation de la popup Runa.

## 3. macOS

### Presse-papiers

- Polling ultra-léger toutes les **75 ms** sur `NSPasteboard.general.changeCount` (différé S6 ; lecture/écriture via `pbpaste`/`pbcopy` déjà opérationnelles pour le remplacement).

### Focus et injection

- Capture / restauration du processus frontmost via `osascript` (`System Events` → `WindowToken::Macos { pid }`) avec polling de confirmation jusqu’à 200 ms.
- Collage `Cmd+V` via `System Events` ; si Accessibilité refusée (`1002` / `not allowed`) → `InjectionFallback` explicite avec texte conservé dans le presse-papiers.

### Permissions

- **Accessibilité** (System Settings → Privacy & Security) obligatoire pour focus + injection.
- Accès Presse-papiers : la lecture au déclenchement peut produire une invite ; éviter le polling du contenu.

### Points de friction

- Sans Accessibilité : repli « texte déjà dans le presse-papiers » après hide de la popup.
- AppKit exige que certaines APIs restent sur le thread principal ; le polling peut vivre hors UI tant qu’il ne manipule que `changeCount`.

## 4. Linux — Fedora 44 (Wayland GNOME / KDE)

Un client Wayland non privilégié **ne voit pas** le presse-papiers sous GNOME sans protocole de contrôle. Chaîne de sondes au démarrage :

```mermaid
flowchart TD
  Start[Session_detect] --> Ext[ext_data_control_v1]
  Ext -->|ok| UseExt[Watch_owner_change]
  Ext -->|missing| Wlr[wlr_data_control_unstable_v1]
  Wlr -->|ok| UseWlr[Watch_owner_change]
  Wlr -->|missing| X11{X11_or_XWayland}
  X11 -->|yes| XFixes[XFixesSelectSelectionInput]
  X11 -->|no| Evdev[opt_in_evdev_Ctrl_C]
  Start --> Portal[ashpd_GlobalShortcuts_parallel]
  UseExt --> ReadOnTrigger[Read_clipboard_on_trigger]
  UseWlr --> ReadOnTrigger
  XFixes --> ReadOnTrigger
  Evdev --> Impulses[Ctrl_C_impulses_only]
  Portal --> Immediate[Immediate_TriggerFired]
```

Le portail `ashpd` GlobalShortcuts est tenté **en parallèle** après la sélection du backend clipboard (pas en chaîne après evdev). Il peut coexister avec data-control / XFixes / evdev.

### Niveau 1 — Data control / XFixes

- `ext-data-control-v1` (protocoles récents) ou `wlr-data-control-unstable-v1` (KDE / compositors wlroots) :
  - Suivi des offres par `ObjectId` + destruction propre des offres remplacées ou `primary_selection`.
  - Filtre strict sur MIME texte (`text/plain*`, `UTF8_STRING`, `STRING`) ; ignore la phase d’initialisation et les lectures internes ; coalesce `85 ms`, suppression écriture interne `350 ms` ; lecture pipe non-bloquante (`poll` timeout `1500 ms`).
- Si session **X11 pure** (`DISPLAY` sans `WAYLAND_DISPLAY`) : `XFixesSelectSelectionInput` uniquement sur `SET_SELECTION_OWNER` ; ignore `owner == 0`, notre propre PID et les gestionnaires de presse-papiers connus (`klipper`, `copyq`, `gpaste`, `parcellite`, `clipit`, `diodon`, `xfce4-clipman`, `qlipper`, `greenclip`).
- Sous Wayland sans data-control (ex. GNOME même avec XWayland présent) : XFixes XWayland est volontairement ignoré pour la détection ; privilégier `evdev` opt-in ou le portail `GlobalShortcuts`.
- **Implémentation (S3+) :** `crates/platform-engine/src/linux/` — sélection pure dans `linux_select.rs` ; thread `lin-clipboard`.

#### GNOME vs KDE (attendu)

| Session | Chemin typique | Notes |
| --- | --- | --- |
| Fedora KDE Wayland | `wlr-data-control` | Owner change → impulsions ; lecture au trigger |
| Fedora GNOME Wayland | souvent **sans** data-control | `evdev` opt-in + portail `GlobalShortcuts` ; I/O via `wl-paste`/`wl-copy` (ou `xclip` si XWayland) |
| X11 pur | `XFixes` (ou `evdev` opt-in) | Focus `_NET_*` + XTest Ctrl+V |

### Niveau 2 — Fallbacks

| Mécanisme | Usage | Contraintes |
| --- | --- | --- |
| evdev `/dev/input` | Détecter double Ctrl+C si aucun data-control (ou prioritaire si opt-in) | Opt-in `linux_evdev_opt_in` (configurable dans Paramètres > Système) ; groupe `input` (diagnostic + commande `usermod` copiable dans l’UI) ; claviers disposant de `KEY_C` + `Ctrl` uniquement ; filtre `KEY_C` press (`value == 1`) avec `Ctrl` sans `Shift`/`Alt`/`Meta` ; aucune persistance ; I/O presse-papiers séparée (X11 natif ou `wl-paste`/`wl-copy`/`xclip`) |
| `ashpd` GlobalShortcuts | Raccourci alternatif configurable (`linux_portal_shortcut`, défaut `CTRL+SHIFT+SPACE`, éditable dans Paramètres > Système) | **Ne doit pas** être Ctrl+C ; activation = ouverture **immédiate** (pas un 2ᵉ double-tap) ; démarrable **sans** data-control (GNOME Wayland pur) si le bind portail réussit ; session conservée vivante et fermée proprement à l’arrêt |
| Repli clipboard | Après validation UI | Toujours disponible ; message `InjectionFallback` sous Wayland |

### Focus et injection

- Session X11 pure (`WAYLAND_DISPLAY` absent) : capture `WindowToken::Linux { pid, window_id }` via `_NET_ACTIVE_WINDOW` / `_NET_WM_PID` ; restore ciblé sur `window_id` (repli `_NET_CLIENT_LIST` / `_NET_CLIENT_LIST_STACKING`) avec confirmation active (200 ms) ; collage XTest avec résolution dynamique des keycodes (`GetKeyboardMapping` pour AZERTY/QWERTY/Bépo), attente relâchement via `QueryKeymap` et `Ctrl+Shift+V` automatique dans les terminaux (`WM_CLASS`).
- Session Wayland : capture `WindowToken::Linux { pid: 0, window_id: None }` pour autoriser **Remplacer** ; injection via portail `ashpd` `RemoteDesktop` (session mise en cache + `PersistMode::ExplicitlyRevoked` + `restore_token` + keysyms XKB), repli `wtype` (compositors wlroots), sinon `InjectionFallback` avec texte déjà dans le presse-papiers.
- Caret Linux : sonde AT-SPI2 (`caret_atspi`) avec repli centre moniteur.

### Permissions et SELinux

- Groupe `input` pour evdev (opt-in).
- Portails XDG Desktop Portal (Flatpak ou session native).
- Si SELinux est en mode bloquant et refuse l’accès aux devices / portails : signaler clairement dans les logs et l’UI (`RunaError::PlatformPermission`).

## 5. Contrat commun `TriggerEngine`

1. Démarrer le watcher OS adapté.
2. Convertir chaque notification en `ClipboardImpulse` (`sequence_hint` optionnel, `immediate`, `at`, `requires_clipboard_change`) — **sans** contenu clipboard ni `text_hash`.
3. Passer l’impulsion à `SequenceDetector::record` (cadence configurable `200..800 ms`, défaut `400 ms`, 2 hits + anti-rebond `min_interval_ms` et refroidissement `cooldown_ms = 500 ms`) sauf si `immediate` (portail → Fired direct).
4. Sur `TriggerFired` : vérifier `!is_self_foreground()` et `verify_clipboard_ready` (si `requires_clipboard_change`) → `WindowFocus::capture` **avant** l’émission preview → émettre `TriggerEvent` preview (`is_preview: true`, texte vide) pour `show()` → lire clipboard (retries) → émettre `TriggerEvent` hydraté (`is_preview: false`). Timings `capture_ms` / `show_ms` / `clipboard_ready_ms` = logs uniquement.
5. Arrêt propre : désenregistrer le listener, joindre les threads dédiés.

## 6. Matrice de tests manuels (passe d’implémentation)

- [x] Windows 11 : Ctrl+C+C ouvre la popup avec texte source (S1-4 / S1-5, 2026-10-24).
- [ ] macOS : popup &lt; 50 ms ; Accessibilité refusée → repli clipboard.
- [ ] Fedora GNOME Wayland : data-control absent → fallback documenté.
- [ ] Fedora KDE Wayland : `wlr-data-control` opérationnel.
- [ ] Session X11 : XFixes.
- [ ] Remplacement Entrée : focus restauré + collage.
