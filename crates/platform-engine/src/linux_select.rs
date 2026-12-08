//! Sélection pure du backend clipboard Linux (testable hors `cfg(linux)`).

/// Nature de la session d'affichage détectée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    /// Session Wayland (y compris avec XWayland présent).
    Wayland,
    /// X11 natif (`DISPLAY` présent sans `WAYLAND_DISPLAY`).
    X11Pure,
    /// Aucun affichage détecté.
    Unknown,
}

/// Résultat d'une sonde protocole / capacité.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeResult {
    Available,
    Missing,
}

/// Backend clipboard choisi après la chaîne de sondes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardBackend {
    ExtDataControl,
    WlrDataControl,
    XFixes,
    Evdev,
}

/// Entrées observées pour la sélection (injectables en test).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbeInputs {
    pub session: SessionKind,
    pub ext_data_control: ProbeResult,
    pub wlr_data_control: ProbeResult,
    pub linux_evdev_opt_in: bool,
}

/// Raison d'échec quand aucun backend n'est disponible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectFailure {
    /// Wayland sans data-control et evdev désactivé.
    NeedEvdevOptIn,
    /// Session inconnue / sans chemin viable.
    Unsupported,
}

/// Chaîne : ext → wlr → evdev opt-in (si activé) → XFixes (X11 pur uniquement).
/// Sous Wayland sans data-control (ex. GNOME même avec XWayland), XFixes XWayland est évité
/// car bruité ; on privilégie evdev opt-in ou le portail GlobalShortcuts.
pub fn select_clipboard_backend(inputs: ProbeInputs) -> Result<ClipboardBackend, SelectFailure> {
    if inputs.ext_data_control == ProbeResult::Available {
        return Ok(ClipboardBackend::ExtDataControl);
    }
    if inputs.wlr_data_control == ProbeResult::Available {
        return Ok(ClipboardBackend::WlrDataControl);
    }
    if inputs.linux_evdev_opt_in {
        return Ok(ClipboardBackend::Evdev);
    }
    match inputs.session {
        SessionKind::X11Pure => Ok(ClipboardBackend::XFixes),
        SessionKind::Wayland => Err(SelectFailure::NeedEvdevOptIn),
        SessionKind::Unknown => Err(SelectFailure::Unsupported),
    }
}

/// Détecte si un raccourci GlobalShortcuts normalise vers Ctrl+C (interdit).
///
/// Accepte les séparateurs `+`, `-`, espace ; ignore la casse et l'ordre des modificateurs.
pub fn shortcut_is_ctrl_c(spec: &str) -> bool {
    let normalized = spec.trim().to_ascii_uppercase().replace('-', "+");
    if normalized.is_empty() {
        return false;
    }
    let parts: Vec<&str> = normalized
        .split(|c: char| c == '+' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();

    let mut has_ctrl = false;
    let mut has_c = false;
    let mut has_extra_mod = false;
    let mut has_extra_key = false;

    for part in parts {
        match part {
            "CTRL" | "CONTROL" | "PRIMARY" => has_ctrl = true,
            "C" => {
                if has_c {
                    has_extra_key = true;
                } else {
                    has_c = true;
                }
            }
            "SHIFT" | "ALT" | "META" | "SUPER" | "HYPER" | "MOD1" | "MOD2" | "MOD3" | "MOD4"
            | "MOD5" | "LOGO" => has_extra_mod = true,
            _ => has_extra_key = true,
        }
    }

    has_ctrl && has_c && !has_extra_mod && !has_extra_key
}

/// Détecte un terminal Linux via `WM_CLASS` (collage par `Ctrl+Shift+V`).
pub fn is_linux_terminal_wm_class(wm_class: &str) -> bool {
    const TERMINALS: &[&str] = &[
        "gnome-terminal",
        "konsole",
        "alacritty",
        "kitty",
        "wezterm",
        "foot",
        "tilix",
        "terminator",
        "xfce4-terminal",
        "xterm",
        "urxvt",
        "st",
        "ghostty",
        "ptyxis",
        "kgx",
        "cosmic-term",
    ];
    let lower = wm_class.to_ascii_lowercase();
    lower
        .split('\0')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .any(|part| TERMINALS.iter().any(|t| part == *t || part.contains(t)))
}

/// Résout un keycode X11 depuis `GetKeyboardMapping` pour une liste de keysyms cibles.
pub fn find_keycode_for_keysyms(
    min_keycode: u8,
    keysyms_per_keycode: u8,
    keysyms: &[u32],
    targets: &[u32],
) -> Option<u8> {
    let stride = usize::from(keysyms_per_keycode);
    if stride == 0 || targets.is_empty() {
        return None;
    }
    for (idx, chunk) in keysyms.chunks_exact(stride).enumerate() {
        if chunk.iter().any(|ks| targets.contains(ks)) {
            let kc = u16::from(min_keycode).saturating_add(idx as u16);
            return u8::try_from(kc).ok();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kde_wlr_preferred_over_evdev() {
        let backend = select_clipboard_backend(ProbeInputs {
            session: SessionKind::Wayland,
            ext_data_control: ProbeResult::Missing,
            wlr_data_control: ProbeResult::Available,
            linux_evdev_opt_in: true,
        });
        assert_eq!(backend, Ok(ClipboardBackend::WlrDataControl));
    }

    #[test]
    fn ext_beats_wlr() {
        let backend = select_clipboard_backend(ProbeInputs {
            session: SessionKind::Wayland,
            ext_data_control: ProbeResult::Available,
            wlr_data_control: ProbeResult::Available,
            linux_evdev_opt_in: false,
        });
        assert_eq!(backend, Ok(ClipboardBackend::ExtDataControl));
    }

    #[test]
    fn gnome_without_protocol_needs_evdev_or_fails() {
        let fail = select_clipboard_backend(ProbeInputs {
            session: SessionKind::Wayland,
            ext_data_control: ProbeResult::Missing,
            wlr_data_control: ProbeResult::Missing,
            linux_evdev_opt_in: false,
        });
        assert_eq!(fail, Err(SelectFailure::NeedEvdevOptIn));

        let ok = select_clipboard_backend(ProbeInputs {
            session: SessionKind::Wayland,
            ext_data_control: ProbeResult::Missing,
            wlr_data_control: ProbeResult::Missing,
            linux_evdev_opt_in: true,
        });
        assert_eq!(ok, Ok(ClipboardBackend::Evdev));
    }

    #[test]
    fn x11_uses_xfixes() {
        let backend = select_clipboard_backend(ProbeInputs {
            session: SessionKind::X11Pure,
            ext_data_control: ProbeResult::Missing,
            wlr_data_control: ProbeResult::Missing,
            linux_evdev_opt_in: false,
        });
        assert_eq!(backend, Ok(ClipboardBackend::XFixes));
    }

    #[test]
    fn x11_with_evdev_opt_in_prefers_evdev() {
        let backend = select_clipboard_backend(ProbeInputs {
            session: SessionKind::X11Pure,
            ext_data_control: ProbeResult::Missing,
            wlr_data_control: ProbeResult::Missing,
            linux_evdev_opt_in: true,
        });
        assert_eq!(backend, Ok(ClipboardBackend::Evdev));
    }

    #[test]
    fn unknown_without_evdev_unsupported() {
        let fail = select_clipboard_backend(ProbeInputs {
            session: SessionKind::Unknown,
            ext_data_control: ProbeResult::Missing,
            wlr_data_control: ProbeResult::Missing,
            linux_evdev_opt_in: false,
        });
        assert_eq!(fail, Err(SelectFailure::Unsupported));
    }

    #[test]
    fn shortcut_ctrl_c_variants_forbidden() {
        assert!(shortcut_is_ctrl_c("CTRL+C"));
        assert!(shortcut_is_ctrl_c("ctrl-c"));
        assert!(shortcut_is_ctrl_c("Control+C"));
        assert!(shortcut_is_ctrl_c("PRIMARY+C"));
        assert!(shortcut_is_ctrl_c("  Ctrl + C  "));
    }

    #[test]
    fn shortcut_with_shift_allowed() {
        assert!(!shortcut_is_ctrl_c("CTRL+SHIFT+SPACE"));
        assert!(!shortcut_is_ctrl_c("CTRL+SHIFT+C"));
        assert!(!shortcut_is_ctrl_c("ALT+C"));
        assert!(!shortcut_is_ctrl_c(""));
    }

    #[test]
    fn terminal_wm_class_detection() {
        assert!(is_linux_terminal_wm_class("gnome-terminal-server\0Gnome-terminal"));
        assert!(is_linux_terminal_wm_class("Alacritty\0Alacritty"));
        assert!(is_linux_terminal_wm_class("org.wezfurlong.wezterm"));
        assert!(is_linux_terminal_wm_class("kitty"));
        assert!(!is_linux_terminal_wm_class("code\0Code"));
        assert!(!is_linux_terminal_wm_class("firefox\0Navigator"));
        assert!(!is_linux_terminal_wm_class(""));
    }

    #[test]
    fn find_keycode_resolves_layout_mapping() {
        // min=8, stride=2: kc 8 -> [0x61, 0x41] ('a'), kc 9 -> [0x76, 0x56] ('v'), kc 10 -> [0xffe3, 0] (Ctrl_L)
        let mapping = [0x61, 0x41, 0x76, 0x56, 0xffe3, 0];
        assert_eq!(find_keycode_for_keysyms(8, 2, &mapping, &[0x76, 0x56]), Some(9));
        assert_eq!(find_keycode_for_keysyms(8, 2, &mapping, &[0xffe3]), Some(10));
        assert_eq!(find_keycode_for_keysyms(8, 2, &mapping, &[0xffff]), None);
        assert_eq!(find_keycode_for_keysyms(8, 0, &mapping, &[0x76]), None);
    }
}
