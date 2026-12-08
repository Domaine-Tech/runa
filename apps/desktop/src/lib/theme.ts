import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  AccentPreset,
  ThemeMode,
  Tone,
  UiConfig,
  UiDensity,
  WritingContext,
} from "./bindings";

export type ResolvedAppearance = "dark" | "light";

export type ThemeUi = {
  theme_mode: ThemeMode;
  accent: AccentPreset;
  density: UiDensity;
  custom_accent_hex?: string | null;
  font_family?: string | null;
};

let mediaListener: ((e: MediaQueryListEvent) => void) | null = null;
let mediaQuery: MediaQueryList | null = null;

function systemAppearance(): ResolvedAppearance {
  if (typeof window === "undefined" || !window.matchMedia) {
    return "dark";
  }
  return window.matchMedia("(prefers-color-scheme: light)").matches
    ? "light"
    : "dark";
}

function resolveAppearance(mode: ThemeMode): ResolvedAppearance {
  if (mode === "system") {
    return systemAppearance();
  }
  return mode;
}

async function syncNativeTheme(mode: ThemeMode): Promise<void> {
  try {
    const win = getCurrentWindow();
    if (mode === "system") {
      await win.setTheme(null);
    } else {
      await win.setTheme(mode);
    }
  } catch {
    // Permission ou runtime hors Tauri — ignorer.
  }
}

function attachSystemListener(
  mode: ThemeMode,
  accent: AccentPreset,
  density: UiDensity,
  customAccentHex?: string | null,
  fontFamily?: string | null,
) {
  if (mediaQuery && mediaListener) {
    mediaQuery.removeEventListener("change", mediaListener);
    mediaQuery = null;
    mediaListener = null;
  }
  if (mode !== "system" || typeof window === "undefined" || !window.matchMedia) {
    return;
  }
  mediaQuery = window.matchMedia("(prefers-color-scheme: light)");
  mediaListener = () => {
    applyThemeAttributes(mode, accent, density, customAccentHex, fontFamily);
  };
  mediaQuery.addEventListener("change", mediaListener);
}

function hexToRgbTriplet(hex: string): { rgb: string; fg: string } | null {
  const clean = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) {
    return null;
  }
  const r = Number.parseInt(clean.slice(0, 2), 16);
  const g = Number.parseInt(clean.slice(2, 4), 16);
  const b = Number.parseInt(clean.slice(4, 6), 16);
  // Luminance relative WCAG pour contraster --runa-accent-fg.
  const luminance = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
  return {
    rgb: `${r} ${g} ${b}`,
    fg: luminance > 0.6 ? "9 9 11" : "255 255 255",
  };
}

function applyThemeAttributes(
  mode: ThemeMode,
  accent: AccentPreset,
  density: UiDensity,
  customAccentHex?: string | null,
  fontFamily?: string | null,
): void {
  const root = document.documentElement;
  root.dataset.appearance = resolveAppearance(mode);
  root.dataset.accent = accent;
  root.dataset.density = density;

  const parsedAccent =
    accent === "custom" && customAccentHex
      ? hexToRgbTriplet(customAccentHex)
      : null;

  if (parsedAccent) {
    root.style.setProperty("--runa-accent", parsedAccent.rgb);
    root.style.setProperty("--runa-accent-fg", parsedAccent.fg);
  } else {
    root.style.removeProperty("--runa-accent");
    root.style.removeProperty("--runa-accent-fg");
  }

  if (fontFamily && fontFamily !== "system") {
    root.style.setProperty("--runa-font-family", fontFamily);
  } else {
    root.style.removeProperty("--runa-font-family");
  }
}

/** Normalise une UiConfig partielle (configs TOML anciennes / export specta). */
export function normalizeThemeUi(
  ui: Partial<ThemeUi> | UiConfig | null | undefined,
): ThemeUi {
  return {
    theme_mode: ui?.theme_mode ?? "dark",
    accent: ui?.accent ?? "indigo",
    density: ui?.density ?? "comfortable",
    custom_accent_hex: ui?.custom_accent_hex ?? null,
    font_family: ui?.font_family ?? null,
  };
}

/**
 * Applique le thème sur `<html>` et aligne le thème natif de la fenêtre.
 * La popup force toujours `compact`.
 */
export function applyTheme(
  ui: ThemeUi | UiConfig,
  options?: { forceCompact?: boolean },
): void {
  const normalized = normalizeThemeUi(ui);
  const density: UiDensity =
    options?.forceCompact === true ? "compact" : normalized.density;
  applyThemeAttributes(
    normalized.theme_mode,
    normalized.accent,
    density,
    normalized.custom_accent_hex,
    normalized.font_family,
  );
  attachSystemListener(
    normalized.theme_mode,
    normalized.accent,
    density,
    normalized.custom_accent_hex,
    normalized.font_family,
  );
  void syncNativeTheme(normalized.theme_mode);
}

export const THEME_MODE_OPTIONS: { id: ThemeMode; label: string }[] = [
  { id: "system", label: "Système" },
  { id: "dark", label: "Sombre" },
  { id: "light", label: "Clair" },
];

export const ACCENT_OPTIONS: { id: AccentPreset; label: string }[] = [
  { id: "indigo", label: "Indigo" },
  { id: "slate", label: "Ardoise" },
  { id: "emerald", label: "Émeraude" },
  { id: "amber", label: "Ambre" },
  { id: "custom", label: "Libre" },
];

export const FONT_OPTIONS: { id: string; label: string }[] = [
  { id: "system", label: "Défaut" },
  { id: "ui-monospace, monospace", label: "Mono" },
  { id: "ui-serif, Georgia, serif", label: "Sérif" },
];

export const DENSITY_OPTIONS: { id: UiDensity; label: string }[] = [
  { id: "comfortable", label: "Confortable" },
  { id: "compact", label: "Compact" },
];

export const TONE_LABELS: Record<Tone, string> = {
  faithful: "Fidèle",
  fluid: "Fluide",
  formal: "Formel",
  friendly: "Amical",
  concise: "Concis",
};

export const TONE_DESCRIPTIONS: Record<Tone, string> = {
  faithful: "Correction stricte (orthographe, grammaire, accords) sans reformuler",
  fluid: "Reformulation naturelle et agréable à lire en gardant le sens",
  formal: "Registre professionnel et soigné (vouvoiement si applicable)",
  friendly: "Ton chaleureux, bienveillant et naturel sans rien inventer",
  concise: "Supprime le superflu et les répétitions sans dénaturer le sens",
};

export const CONTEXT_LABELS: Record<WritingContext, string> = {
  general: "Général",
  mail: "Mail",
  chat: "Chat",
  note: "Note",
};

export const CONTEXT_DESCRIPTIONS: Record<WritingContext, string> = {
  general: "Contexte neutre sans contrainte de canal",
  mail: "Phrases complètes et structurées pour un e-mail",
  chat: "Court et direct pour messagerie instantanée",
  note: "Mémo synthétique, listes à puces conservées",
};
