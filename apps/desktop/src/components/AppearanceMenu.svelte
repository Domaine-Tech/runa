<script lang="ts">
  import type {
    AccentPreset,
    AiRuntimeInfo,
    ModelProfileId,
    ModelProfileInfo,
    ThemeMode,
    TriggerRuntimeInfo,
    UiDensity,
    UpdateStatus,
  } from "../lib/bindings";
  import {
    ACCENT_OPTIONS,
    DENSITY_OPTIONS,
    FONT_OPTIONS,
    THEME_MODE_OPTIONS,
  } from "../lib/theme";

  type SettingsTab = "appearance" | "ai" | "system";

  interface Props {
    themeMode: ThemeMode;
    accent: AccentPreset;
    density: UiDensity;
    customAccentHex: string | null;
    fontFamily: string | null;
    gpuLayers: number;
    inlineReplaceMode: boolean;
    launchAtLogin: boolean;
    sequenceWindowMs: number;
    linuxEvdevOptIn: boolean;
    linuxPortalShortcut: string;
    triggerInfo: TriggerRuntimeInfo | null;
    updateStatus: UpdateStatus;
    appVersion: string;
    modelProfiles: ModelProfileInfo[];
    runtimeInfo: AiRuntimeInfo | null;
    downloadBusy: boolean;
    frenchTypography: boolean;
    promptLookupSpeculation: boolean;
    autoRerunOnOptionChange: boolean;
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
    onTriggerWindowMs: (windowMs: number) => void;
    onLinuxTriggerOptions: (evdevOptIn: boolean, portalShortcut: string) => void;
    onCopyCommand: (text: string, label: string) => void;
    onCheckUpdate: () => void;
    onInstallUpdate: () => void;
    onSelectProfile: (profile: ModelProfileId) => void;
    onDownloadProfile: (profile: ModelProfileId) => void;
    onAiPreferences: (prefs: {
      frenchTypography: boolean;
      promptLookupSpeculation: boolean;
      autoRerunOnOptionChange: boolean;
    }) => void;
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
    sequenceWindowMs,
    linuxEvdevOptIn,
    linuxPortalShortcut,
    triggerInfo,
    updateStatus,
    appVersion,
    modelProfiles,
    runtimeInfo,
    downloadBusy,
    frenchTypography,
    promptLookupSpeculation,
    autoRerunOnOptionChange,
    onchange,
    onGpuLayers,
    onInlineReplaceMode,
    onLaunchAtLogin,
    onTriggerWindowMs,
    onLinuxTriggerOptions,
    onCopyCommand,
    onCheckUpdate,
    onInstallUpdate,
    onSelectProfile,
    onDownloadProfile,
    onAiPreferences,
  }: Props = $props();

  let open = $state(false);
  let activeTab = $state<SettingsTab>("appearance");
  let portalShortcutDraft = $state("");

  $effect(() => {
    portalShortcutDraft = linuxPortalShortcut;
  });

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
      customAccentHex:
        partial.customAccentHex !== undefined
          ? partial.customAccentHex
          : customAccentHex,
      fontFamily:
        partial.fontFamily !== undefined ? partial.fontFamily : fontFamily,
    });
  }

  function formatGb(bytes: number): string {
    return `${(bytes / 1_000_000_000).toFixed(1)} Go`;
  }

  function onMenuKeydown(e: KeyboardEvent) {
    if (open && e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      open = false;
    }
  }

  const gpuOptions = [
    { value: -1, label: "Auto GPU" },
    { value: 0, label: "CPU seul" },
    { value: 16, label: "16 couches" },
    { value: 32, label: "32 couches" },
  ];

  const cadenceOptions = [
    { value: 300, label: "300 ms · Rapide" },
    { value: 400, label: "400 ms · Standard" },
    { value: 550, label: "550 ms · Confort" },
  ];

  const tabs: { id: SettingsTab; label: string }[] = [
    { id: "appearance", label: "Apparence" },
    { id: "ai", label: "IA" },
    { id: "system", label: "Système" },
  ];

  let updateBusy = $derived(
    updateStatus.status === "checking" ||
      updateStatus.status === "downloading" ||
      updateStatus.status === "installing",
  );
</script>

<svelte:window onkeydown={onMenuKeydown} />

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
      aria-label="Fermer le menu paramètres"
      onclick={() => (open = false)}
    ></button>
    <div
      class="absolute right-0 top-full z-50 mt-1 max-h-[85vh] w-80 overflow-y-auto rounded-lg border border-runa-border bg-runa-panel p-3 shadow-lg"
      role="dialog"
      aria-label="Paramètres Runa"
    >
      <div class="mb-3 flex gap-1 rounded-lg bg-runa-chip p-0.5 text-xs">
        {#each tabs as tab (tab.id)}
          <button
            type="button"
            class="flex-1 rounded-md px-2 py-1 text-xs transition-colors {activeTab ===
            tab.id
              ? 'bg-runa-accent font-medium text-runa-accent-fg'
              : 'text-runa-muted hover:text-runa-text'}"
            onclick={() => (activeTab = tab.id)}
          >
            {tab.label}
          </button>
        {/each}
      </div>

      {#if activeTab === "appearance"}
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
        <div class="flex flex-wrap gap-1">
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
      {:else if activeTab === "ai"}
        {#if modelProfiles.length > 0}
          <div class="mb-1 flex items-center justify-between">
            <p class="text-[10px] uppercase tracking-wider text-runa-muted">Modèle IA local</p>
            {#if runtimeInfo}
              <span class="text-[10px] text-runa-muted">
                {#if !runtimeInfo.llama_enabled}
                  Stub IA
                {:else if runtimeInfo.gpu_compiled && runtimeInfo.gpu_available}
                  GPU Vulkan prêt
                {:else}
                  CPU seul
                {/if}
              </span>
            {/if}
          </div>
          <div class="mb-2.5 space-y-1.5">
            {#each modelProfiles as prof (prof.id)}
              <div class="rounded-md border border-runa-border/70 bg-runa-chip/35 p-2 text-xs">
                <div class="flex items-start justify-between gap-1.5">
                  <div class="min-w-0">
                    <p class="truncate font-medium text-runa-text" title={prof.name}>
                      {prof.name}
                    </p>
                    <p class="text-[10px] text-runa-muted">
                      {formatGb(prof.size_bytes)} · VRAM {prof.recommended_vram_gb}+ Go
                    </p>
                  </div>
                  {#if prof.active}
                    <span class="shrink-0 rounded bg-runa-accent px-1.5 py-0.5 text-[10px] text-runa-accent-fg">
                      Actif
                    </span>
                  {:else if prof.installed}
                    <button
                      type="button"
                      class="shrink-0 rounded bg-runa-chip px-2 py-0.5 text-[10px] text-runa-text hover:bg-runa-chipHover"
                      onclick={() => onSelectProfile(prof.id)}
                    >
                      Activer
                    </button>
                  {:else}
                    <button
                      type="button"
                      disabled={downloadBusy}
                      class="shrink-0 rounded bg-runa-chip px-2 py-0.5 text-[10px] text-runa-text hover:bg-runa-chipHover disabled:opacity-40"
                      onclick={() => onDownloadProfile(prof.id)}
                    >
                      Télécharger
                    </button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        {/if}

        <p class="mb-1 text-[10px] uppercase tracking-wider text-runa-muted">Accélération GPU</p>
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

        <p class="mb-1 text-[10px] uppercase tracking-wider text-runa-muted">Moteur & Correction</p>
        <div class="space-y-1">
          <label
            class="flex cursor-pointer items-center gap-2 rounded-md px-1 py-0.5 text-xs text-runa-text hover:bg-runa-chip/30"
          >
            <input
              type="checkbox"
              class="accent-runa-accent"
              checked={frenchTypography}
              onchange={(e) =>
                onAiPreferences({
                  frenchTypography: e.currentTarget.checked,
                  promptLookupSpeculation,
                  autoRerunOnOptionChange,
                })}
            />
            <span>Typographie FR (espaces insécables)</span>
          </label>

          <label
            class="flex cursor-pointer items-center gap-2 rounded-md px-1 py-0.5 text-xs text-runa-text hover:bg-runa-chip/30"
          >
            <input
              type="checkbox"
              class="accent-runa-accent"
              checked={promptLookupSpeculation}
              onchange={(e) =>
                onAiPreferences({
                  frenchTypography,
                  promptLookupSpeculation: e.currentTarget.checked,
                  autoRerunOnOptionChange,
                })}
            />
            <span>Spéculation rapide (Prompt Lookup)</span>
          </label>

          <label
            class="flex cursor-pointer items-center gap-2 rounded-md px-1 py-0.5 text-xs text-runa-text hover:bg-runa-chip/30"
          >
            <input
              type="checkbox"
              class="accent-runa-accent"
              checked={autoRerunOnOptionChange}
              onchange={(e) =>
                onAiPreferences({
                  frenchTypography,
                  promptLookupSpeculation,
                  autoRerunOnOptionChange: e.currentTarget.checked,
                })}
            />
            <span>Relancer auto au changement d’option</span>
          </label>
        </div>
      {:else}
        <p class="mb-1 text-[10px] uppercase tracking-wider text-runa-muted">
          Déclencheur Ctrl+C+C
        </p>
        <div class="mb-2.5 rounded-md border border-runa-border/70 bg-runa-chip/35 p-2 text-xs">
          <div class="mb-1.5 flex items-center justify-between gap-2">
            <span class="truncate font-medium text-runa-text">
              {triggerInfo?.backend_label ?? "Initialisation…"}
            </span>
            <span
              class="shrink-0 rounded px-1.5 py-0.5 text-[10px] {triggerInfo?.active
                ? 'bg-runa-insert-bg/60 text-runa-insert-fg'
                : 'bg-runa-delete-bg/60 text-runa-delete-fg'}"
            >
              {triggerInfo?.active ? "Actif" : "Inactif"}
            </span>
          </div>
          {#if triggerInfo?.detail}
            <p class="mb-1.5 text-[10px] text-runa-danger">{triggerInfo.detail}</p>
          {/if}
          <p class="mb-1 text-[10px] text-runa-muted">Cadence double-tap</p>
          <div class="flex flex-wrap gap-1">
            {#each cadenceOptions as opt (opt.value)}
              <button
                type="button"
                class="rounded-md px-2 py-0.5 text-[11px] {sequenceWindowMs === opt.value
                  ? 'bg-runa-accent text-runa-accent-fg'
                  : 'bg-runa-chip text-runa-muted hover:text-runa-text'}"
                onclick={() => onTriggerWindowMs(opt.value)}
              >
                {opt.label}
              </button>
            {/each}
          </div>

          {#if triggerInfo?.linux_info}
            {@const linux = triggerInfo.linux_info}
            <div class="mt-2.5 border-t border-runa-border/60 pt-2">
              <div class="mb-1 flex items-center justify-between">
                <span class="text-[10px] uppercase tracking-wider text-runa-muted">
                  Linux ({linux.session_type})
                </span>
                <span
                  class="rounded px-1.5 py-0.5 text-[10px] {linux.evdev_accessible
                    ? 'bg-runa-insert-bg/60 text-runa-insert-fg'
                    : 'bg-runa-chip text-runa-muted'}"
                >
                  {linux.evdev_accessible ? "Groupe input OK" : "Groupe input requis"}
                </span>
              </div>

              <label
                class="flex cursor-pointer items-start gap-2 rounded-md px-1 py-1 text-xs text-runa-text hover:bg-runa-chip/30"
              >
                <input
                  type="checkbox"
                  class="mt-0.5 accent-runa-accent"
                  checked={linuxEvdevOptIn}
                  onchange={(e) =>
                    onLinuxTriggerOptions(
                      e.currentTarget.checked,
                      portalShortcutDraft.trim() || linuxPortalShortcut,
                    )}
                />
                <span>
                  <span class="block">Activer evdev (Ctrl+C+C sous GNOME Wayland)</span>
                  <span class="block text-[10px] text-runa-muted">
                    Filtre Ctrl+C uniquement, zéro enregistrement de frappes.
                  </span>
                </span>
              </label>

              {#if linux.input_group_command && (linuxEvdevOptIn || !triggerInfo.active)}
                <div class="mt-1.5 rounded border border-runa-border/70 bg-runa-bg/50 p-1.5">
                  <p class="mb-1 text-[10px] text-runa-muted">
                    Ajoutez votre utilisateur au groupe <code>input</code> puis reconnectez votre session :
                  </p>
                  <div class="flex items-center gap-1.5">
                    <code
                      class="min-w-0 flex-1 truncate rounded bg-runa-chip px-1.5 py-0.5 text-[10px] text-runa-text"
                    >
                      {linux.input_group_command}
                    </code>
                    <button
                      type="button"
                      class="shrink-0 rounded bg-runa-accent px-2 py-0.5 text-[10px] text-runa-accent-fg hover:opacity-90"
                      onclick={() =>
                        onCopyCommand(
                          linux.input_group_command ?? "sudo usermod -aG input $USER",
                          "Commande copiée",
                        )}
                    >
                      Copier
                    </button>
                  </div>
                </div>
              {/if}

              <div class="mt-2">
                <label class="mb-1 block text-[10px] text-runa-muted" for="runa-portal-shortcut">
                  Raccourci portail XDG (alternatif)
                </label>
                <div class="flex items-center gap-1.5">
                  <input
                    id="runa-portal-shortcut"
                    type="text"
                    class="min-w-0 flex-1 rounded border border-runa-border bg-runa-panel px-1.5 py-0.5 text-[11px] text-runa-text"
                    bind:value={portalShortcutDraft}
                    placeholder="CTRL+SHIFT+SPACE"
                  />
                  <button
                    type="button"
                    class="shrink-0 rounded bg-runa-chip px-2 py-0.5 text-[11px] text-runa-text hover:bg-runa-chipHover"
                    onclick={() =>
                      onLinuxTriggerOptions(
                        linuxEvdevOptIn,
                        portalShortcutDraft.trim() || "CTRL+SHIFT+SPACE",
                      )}
                  >
                    Appliquer
                  </button>
                </div>
              </div>
            </div>
          {/if}
        </div>

        <p class="mb-1 text-[10px] uppercase tracking-wider text-runa-muted">Comportement</p>
        <div class="mb-2.5 space-y-1">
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

        <p class="mb-1 text-[10px] uppercase tracking-wider text-runa-muted">Mises à jour</p>
        <div class="rounded-md border border-runa-border/70 bg-runa-chip/35 p-2 text-xs">
          <div class="mb-1.5 flex items-center justify-between gap-2">
            <span class="text-runa-muted">Version actuelle</span>
            <span class="font-medium tabular-nums text-runa-text">
              v{appVersion || "—"}
            </span>
          </div>
          <p class="mb-2 text-[11px] text-runa-muted">
            {#if updateStatus.status === "checking"}
              Vérification en cours…
            {:else if updateStatus.status === "up_to_date"}
              Runa est à jour.
            {:else if updateStatus.status === "available"}
              Nouvelle version disponible : v{updateStatus.version}
              {#if updateStatus.auto_install_supported === false && updateStatus.manual_install_hint}
                <span class="mt-1 block text-[10px] text-runa-muted">
                  {updateStatus.manual_install_hint}
                </span>
              {/if}
            {:else if updateStatus.status === "downloading"}
              Téléchargement v{updateStatus.version}…
            {:else if updateStatus.status === "installing"}
              Installation v{updateStatus.version}…
            {:else if updateStatus.status === "error"}
              <span class="text-runa-danger">{updateStatus.message}</span>
            {:else}
              Vérification automatique au démarrage.
            {/if}
          </p>
          <div class="flex gap-1.5">
            <button
              type="button"
              disabled={updateBusy}
              class="flex-1 rounded-md bg-runa-chip px-2 py-1 text-xs text-runa-text hover:bg-runa-chipHover disabled:opacity-45"
              onclick={onCheckUpdate}
            >
              {updateStatus.status === "checking" ? "Vérification…" : "Vérifier"}
            </button>
            {#if updateStatus.status === "available"}
              {#if updateStatus.auto_install_supported !== false}
                <button
                  type="button"
                  class="flex-1 rounded-md bg-runa-accent px-2 py-1 text-xs font-medium text-runa-accent-fg hover:opacity-90"
                  onclick={onInstallUpdate}
                >
                  Installer v{updateStatus.version}
                </button>
              {:else}
                <button
                  type="button"
                  class="flex-1 rounded-md bg-runa-accent px-2 py-1 text-xs font-medium text-runa-accent-fg hover:opacity-90"
                  onclick={() =>
                    onCopyCommand(updateStatus.release_url, "Lien GitHub copié")}
                >
                  Copier lien v{updateStatus.version}
                </button>
              {/if}
            {/if}
          </div>
        </div>
      {/if}
    </div>
  {/if}
</div>
