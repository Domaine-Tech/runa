<script lang="ts">
  import type { AccentPreset, ThemeMode, UiDensity } from "../lib/bindings";
  import {
    ACCENT_OPTIONS,
    DENSITY_OPTIONS,
    FONT_OPTIONS,
    THEME_MODE_OPTIONS,
  } from "../lib/theme";

  interface Props {
    themeMode: ThemeMode;
    accent: AccentPreset;
    density: UiDensity;
    customAccentHex: string | null;
    fontFamily: string | null;
    gpuLayers: number;
    inlineReplaceMode: boolean;
    launchAtLogin: boolean;
    onchange: (next: {
      themeMode: ThemeMode;
      accent: AccentPreset;
      density: UiDensity;
      customAccentHex?: string | null;
      fontFamily?: string | null;
    }) => void;
    onGpuLayers: (layers: number) => void;
    onInlineReplaceMode: (enabled: boolean) => void;
    onLaunchAtLogin: (enabled: boolean) => void;
  }

  let {
    themeMode,
    accent,
    density,
    customAccentHex,
    fontFamily,
    gpuLayers,
    inlineReplaceMode,
    launchAtLogin,
    onchange,
    onGpuLayers,
    onInlineReplaceMode,
    onLaunchAtLogin,
  }: Props = $props();

  let open = $state(false);

  function commit(partial: {
    themeMode?: ThemeMode;
    accent?: AccentPreset;
    density?: UiDensity;
    customAccentHex?: string | null;
    fontFamily?: string | null;
  }) {
    onchange({
      themeMode: partial.themeMode ?? themeMode,
      accent: partial.accent ?? accent,
      density: partial.density ?? density,
      customAccentHex: partial.customAccentHex !== undefined ? partial.customAccentHex : customAccentHex,
      fontFamily: partial.fontFamily !== undefined ? partial.fontFamily : fontFamily,
    });
  }

  const gpuOptions = [
    { value: -1, label: "Auto GPU" },
    { value: 0, label: "CPU seul" },
    { value: 16, label: "16 couches" },
    { value: 32, label: "32 couches" },
  ];
</script>

<div class="relative">
  <button
    type="button"
    class="flex h-7 items-center gap-1.5 rounded-md px-2 text-xs text-runa-muted transition-colors hover:bg-runa-chipHover hover:text-runa-text focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent"
    title="Paramètres & Apparence"
    aria-label="Paramètres & Apparence"
    aria-expanded={open}
    onclick={(e) => {
      e.stopPropagation();
      open = !open;
    }}
  >
    <svg width="14" height="14" viewBox="0 0 14 14" fill="none" aria-hidden="true">
      <circle cx="7" cy="7" r="5.25" stroke="currentColor" stroke-width="1.3" />
      <path
        d="M7 1.75v10.5A5.25 5.25 0 0 0 7 1.75Z"
        fill="currentColor"
        opacity="0.35"
      />
    </svg>
    Paramètres
  </button>

  {#if open}
    <!-- backdrop to close -->
    <button
      type="button"
      class="fixed inset-0 z-40 cursor-default"
      aria-label="Fermer le menu apparence"
      onclick={() => (open = false)}
    ></button>
    <div
      class="absolute right-0 top-full z-50 mt-1 max-h-[85vh] w-64 overflow-y-auto rounded-lg border border-runa-border bg-runa-panel p-3 shadow-lg"
      role="dialog"
      aria-label="Réglages d’apparence"
    >
      <p class="mb-1 text-[10px] uppercase tracking-wider text-runa-muted">Mode</p>
      <div class="mb-2.5 flex flex-wrap gap-1">
        {#each THEME_MODE_OPTIONS as opt (opt.id)}
          <button
            type="button"
            class="rounded-md px-2 py-1 text-xs {themeMode === opt.id
              ? 'bg-runa-accent text-runa-accent-fg'
              : 'bg-runa-chip text-runa-muted hover:text-runa-text'}"
            onclick={() => commit({ themeMode: opt.id })}
          >
            {opt.label}
          </button>
        {/each}
      </div>

      <p class="mb-1 text-[10px] uppercase tracking-wider text-runa-muted">Accent</p>
      <div class="mb-2 flex flex-wrap items-center gap-1">
        {#each ACCENT_OPTIONS as opt (opt.id)}
          <button
            type="button"
            class="rounded-md px-2 py-1 text-xs {accent === opt.id
              ? 'bg-runa-accent text-runa-accent-fg'
              : 'bg-runa-chip text-runa-muted hover:text-runa-text'}"
            onclick={() => commit({ accent: opt.id })}
          >
            {opt.label}
          </button>
        {/each}
      </div>

      {#if accent === "custom"}
        <div class="mb-2.5 flex items-center gap-2 rounded bg-runa-chip/40 p-1.5">
          <input
            type="color"
            class="h-6 w-6 cursor-pointer rounded border-0 bg-transparent p-0"
            value={customAccentHex ?? "#6366f1"}
            oninput={(e) => commit({ customAccentHex: e.currentTarget.value })}
          />
          <input
            type="text"
            class="w-20 rounded border border-runa-border bg-runa-panel px-1.5 py-0.5 text-xs text-runa-text"
            value={customAccentHex ?? "#6366f1"}
            onchange={(e) => commit({ customAccentHex: e.currentTarget.value })}
          />
        </div>
      {/if}

      <p class="mb-1 text-[10px] uppercase tracking-wider text-runa-muted">Police</p>
      <div class="mb-2.5 flex flex-wrap gap-1">
        {#each FONT_OPTIONS as opt (opt.id)}
          <button
            type="button"
            class="rounded-md px-2 py-1 text-xs {(fontFamily ?? 'system') === opt.id
              ? 'bg-runa-accent text-runa-accent-fg'
              : 'bg-runa-chip text-runa-muted hover:text-runa-text'}"
            onclick={() => commit({ fontFamily: opt.id })}
          >
            {opt.label}
          </button>
        {/each}
      </div>

      <p class="mb-1 text-[10px] uppercase tracking-wider text-runa-muted">Densité</p>
      <div class="mb-2.5 flex flex-wrap gap-1">
        {#each DENSITY_OPTIONS as opt (opt.id)}
          <button
            type="button"
            class="rounded-md px-2 py-1 text-xs {density === opt.id
              ? 'bg-runa-accent text-runa-accent-fg'
              : 'bg-runa-chip text-runa-muted hover:text-runa-text'}"
            onclick={() => commit({ density: opt.id })}
          >
            {opt.label}
          </button>
        {/each}
      </div>

      <p class="mb-1 text-[10px] uppercase tracking-wider text-runa-muted">Accélération GPU (BL-005)</p>
      <div class="mb-2.5 flex flex-wrap gap-1">
        {#each gpuOptions as opt (opt.value)}
          <button
            type="button"
            class="rounded-md px-2 py-1 text-xs {gpuLayers === opt.value
              ? 'bg-runa-accent text-runa-accent-fg'
              : 'bg-runa-chip text-runa-muted hover:text-runa-text'}"
            onclick={() => onGpuLayers(opt.value)}
          >
            {opt.label}
          </button>
        {/each}
      </div>

      <p class="mb-1 text-[10px] uppercase tracking-wider text-runa-muted">Options système</p>
      <div class="space-y-1">
        <label
          class="flex cursor-pointer items-center gap-2 rounded-md px-1 py-0.5 text-xs text-runa-text hover:bg-runa-chip/30"
        >
          <input
            type="checkbox"
            class="accent-runa-accent"
            checked={inlineReplaceMode}
            onchange={(e) => onInlineReplaceMode(e.currentTarget.checked)}
          />
          <span>Correction inline (sans popup)</span>
        </label>

        <label
          class="flex cursor-pointer items-center gap-2 rounded-md px-1 py-0.5 text-xs text-runa-text hover:bg-runa-chip/30"
        >
          <input
            type="checkbox"
            class="accent-runa-accent"
            checked={launchAtLogin}
            onchange={(e) => onLaunchAtLogin(e.currentTarget.checked)}
          />
          <span>Lancer au démarrage</span>
        </label>
      </div>
    </div>
  {/if}
</div>
