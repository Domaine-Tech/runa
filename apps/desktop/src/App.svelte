<script lang="ts">
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import ActionBar from "./components/ActionBar.svelte";
  import AppearanceMenu from "./components/AppearanceMenu.svelte";
  import AppHeader from "./components/AppHeader.svelte";
  import HistoryPanel from "./components/HistoryPanel.svelte";
  import LanguageBar from "./components/LanguageBar.svelte";
  import ResultPanel from "./components/ResultPanel.svelte";
  import ToneBar from "./components/ToneBar.svelte";
  import UpdateBanner from "./components/UpdateBanner.svelte";
  import {
    commands,
    type AccentPreset,
    type InferenceEvent,
    type ModelDownloadEvent,
    type ModelProfileId,
    type RunaError,
    type ThemeMode,
    type TriggerEvent,
    type UiConfig,
    type UiDensity,
    type UpdateStatus,
  } from "./lib/bindings";
  import { store } from "./lib/store.svelte";
  import { applyTheme, normalizeThemeUi } from "./lib/theme";

  let themeMode = $state<ThemeMode>("dark");
  let accent = $state<AccentPreset>("indigo");
  let density = $state<UiDensity>("comfortable");
  let customAccentHex = $state<string | null>(null);
  let fontFamily = $state<string | null>(null);
  let launchAtLogin = $state(true);
  let appVersion = $state("");
  let modelPath = $state("");
  let downloadBusy = $state(false);
  let downloadLabel = $state<string | null>(null);
  let downloadPct = $state<number | null>(null);
  const isLinux = typeof navigator !== "undefined" && /linux/i.test(navigator.userAgent);
  let isMaximized = $state(false);

  let useGnomeRoundedCorners = $derived(isLinux && !isMaximized);

  let updateAvailableVersion = $derived(
    store.updateStatus.status === "available" ? store.updateStatus.version : null,
  );
  let canRunAi = $derived(
    !store.streaming && store.clipboardText.trim().length > 0,
  );

  function formatError(err: RunaError): string {
    if (err.kind === "cancelled") return "annulé";
    return err.message;
  }

  function applyUiConfig(ui: UiConfig) {
    const normalized = normalizeThemeUi(ui);
    themeMode = normalized.theme_mode;
    accent = normalized.accent;
    density = normalized.density;
    customAccentHex = normalized.custom_accent_hex ?? null;
    fontFamily = normalized.font_family ?? null;
    applyTheme(normalized, { forceCompact: store.windowMode === "popup" });
  }

  async function refreshCanReplace() {
    const result = await commands.hasReplaceOrigin();
    if (result.status === "ok") {
      store.canReplace = result.data;
    }
  }

  async function refreshDiff() {
    if (!store.clipboardText || !store.resultText) {
      store.setDiff([]);
      return;
    }
    if (store.clipboardText === store.resultText) {
      store.setDiff([]);
      return;
    }
    const result = await commands.wordDiffCmd(
      store.clipboardText,
      store.resultText,
    );
    if (result.status === "ok") {
      store.setDiff(result.data);
    }
  }

  async function persistTheme(next: {
    themeMode: ThemeMode;
    accent: AccentPreset;
    density: UiDensity;
    customAccentHex?: string | null;
    fontFamily?: string | null;
  }) {
    const result = await commands.setUiTheme(
      next.themeMode,
      next.accent,
      next.density,
      next.customAccentHex !== undefined ? next.customAccentHex : customAccentHex,
      next.fontFamily !== undefined ? next.fontFamily : fontFamily,
    );
    if (result.status === "ok") {
      applyUiConfig(result.data);
    } else {
      store.errorMessage = formatError(result.error);
    }
  }

  async function persistLaunchAtLogin(enabled: boolean) {
    const previous = launchAtLogin;
    launchAtLogin = enabled;
    const result = await commands.setLaunchAtLogin(enabled);
    if (result.status === "ok") {
      launchAtLogin = result.data;
    } else {
      launchAtLogin = previous;
      store.errorMessage = formatError(result.error);
    }
  }

  async function onGpuLayers(layers: number) {
    store.gpuLayers = layers;
    const result = await commands.setAiGpuLayers(layers);
    if (result.status === "error") {
      store.errorMessage = formatError(result.error);
    }
  }

  async function onInlineReplaceMode(enabled: boolean) {
    store.inlineReplaceMode = enabled;
    const result = await commands.setInlineReplaceMode(enabled);
    if (result.status === "error") {
      store.errorMessage = formatError(result.error);
    }
  }

  async function onTriggerWindowMs(windowMs: number) {
    store.sequenceWindowMs = windowMs;
    const res = await commands.setTriggerWindowMs(windowMs);
    if (res.status === "ok") {
      store.sequenceWindowMs = res.data;
      const infoRes = await commands.getTriggerRuntimeInfo();
      if (infoRes.status === "ok") {
        store.triggerInfo = infoRes.data;
      }
    } else {
      store.errorMessage = formatError(res.error);
    }
  }

  async function onLinuxTriggerOptions(evdevOptIn: boolean, portalShortcut: string) {
    store.errorMessage = null;
    const res = await commands.setLinuxTriggerOptions(evdevOptIn, portalShortcut);
    if (res.status === "ok") {
      store.triggerInfo = res.data;
      store.linuxEvdevOptIn = res.data.linux_info?.evdev_opt_in ?? evdevOptIn;
      store.linuxPortalShortcut = res.data.linux_info?.portal_shortcut ?? portalShortcut;
      store.showToast(
        res.data.active
          ? `Déclencheur Linux actif (${res.data.backend_label})`
          : "Configuration Linux enregistrée",
      );
    } else {
      store.errorMessage = formatError(res.error);
    }
  }

  async function onCopyCommand(text: string, label: string) {
    const res = await commands.copyText(text);
    if (res.status === "ok") {
      store.showToast(label);
    } else {
      store.errorMessage = formatError(res.error);
    }
  }

  async function onCheckUpdate() {
    store.updateBannerDismissed = false;
    const res = await commands.checkForUpdate();
    if (res.status === "ok") {
      store.updateStatus = res.data;
      if (res.data.status === "up_to_date") {
        store.showToast(`Runa v${res.data.current_version} est à jour`);
      }
    } else {
      store.errorMessage = formatError(res.error);
    }
  }

  async function onInstallUpdate() {
    store.updateBannerDismissed = false;
    const res = await commands.installUpdate();
    if (res.status === "error") {
      store.errorMessage = formatError(res.error);
    }
  }

  async function onCopyUpdateLink(url: string) {
    const res = await commands.copyText(url);
    if (res.status === "ok") {
      store.showToast("Lien GitHub copié");
    } else {
      store.errorMessage = formatError(res.error);
    }
  }

  async function refreshModelState() {
    const [profilesRes, runtimeRes] = await Promise.all([
      commands.listModelProfiles(),
      commands.getAiRuntimeInfo(),
    ]);
    if (profilesRes.status === "ok") {
      store.modelProfiles = profilesRes.data;
    }
    if (runtimeRes.status === "ok") {
      store.runtimeInfo = runtimeRes.data;
    }
  }

  async function onSelectProfile(profile: ModelProfileId) {
    store.errorMessage = null;
    const result = await commands.selectModelProfile(profile);
    if (result.status === "ok") {
      if (result.data.trim()) {
        modelPath = result.data;
      }
      await refreshModelState();
    } else {
      store.errorMessage = formatError(result.error);
    }
  }

  async function onDownloadProfile(profile: ModelProfileId) {
    store.errorMessage = null;
    downloadBusy = true;
    downloadPct = 0;
    downloadLabel = "Démarrage…";
    const result = await commands.downloadModelProfile(profile);
    if (result.status === "error") {
      downloadBusy = false;
      downloadPct = null;
      downloadLabel = null;
      store.errorMessage = formatError(result.error);
    }
  }

  async function onAiPreferences(prefs: {
    frenchTypography: boolean;
    promptLookupSpeculation: boolean;
    autoRerunOnOptionChange: boolean;
  }) {
    store.frenchTypography = prefs.frenchTypography;
    store.promptLookupSpeculation = prefs.promptLookupSpeculation;
    store.autoRerunOnOptionChange = prefs.autoRerunOnOptionChange;
    const res = await commands.setAiPreferences(
      prefs.frenchTypography,
      prefs.promptLookupSpeculation,
      prefs.autoRerunOnOptionChange,
    );
    if (res.status === "error") {
      store.errorMessage = formatError(res.error);
    }
  }

  function maybeAutoRerun(tab: "correct" | "translate") {
    if (!store.autoRerunOnOptionChange || !store.clipboardText.trim() || store.streaming) {
      return;
    }
    if (tab === "correct") {
      void runCorrect();
    } else {
      void runTranslate();
    }
  }

  function useResultAsSource() {
    const text = store.effectiveResultText || store.resultText;
    if (!text.trim()) return;
    store.clipboardText = text;
    store.setDiff([]);
  }

  onMount(() => {
    let unlistenTrigger: (() => void) | undefined;
    let unlistenInference: (() => void) | undefined;
    let unlistenTheme: (() => void) | undefined;
    let unlistenDownload: (() => void) | undefined;
    let unlistenInline: (() => void) | undefined;
    let unlistenFocus: (() => void) | undefined;
    let unlistenUpdate: (() => void) | undefined;
    let unlistenResized: (() => void) | undefined;
    const win = getCurrentWindow();
    const label = win.label;
    store.windowMode = label === "main" ? "main" : "popup";

    if (isLinux && store.windowMode === "main") {
      void (async () => {
        try {
          isMaximized = await win.isMaximized();
          unlistenResized = await win.onResized(() => {
            void win
              .isMaximized()
              .then((maximized) => {
                isMaximized = maximized;
              })
              .catch(() => {});
          });
        } catch {
          // best-effort
        }
      })();
    }

    void (async () => {
      try {
        appVersion = await getVersion();
      } catch {
        appVersion = "";
      }

      const cfg = await commands.getConfig();
      if (cfg.status === "ok") {
        applyUiConfig(cfg.data.ui);
        modelPath = cfg.data.ai.model_path;
        launchAtLogin = cfg.data.launch_at_login ?? true;
        store.customTones = cfg.data.ai.custom_tones ?? [];
        store.gpuLayers = cfg.data.ai.n_gpu_layers;
        store.historyEnabled = cfg.data.history?.enabled ?? false;
        store.inlineReplaceMode = cfg.data.trigger.inline_replace_mode ?? false;
        store.sequenceWindowMs = cfg.data.trigger.sequence_window_ms ?? 400;
        store.linuxEvdevOptIn = cfg.data.trigger.linux_evdev_opt_in ?? false;
        store.linuxPortalShortcut =
          cfg.data.trigger.linux_portal_shortcut ?? "CTRL+SHIFT+SPACE";
        store.frenchTypography = cfg.data.ai.french_typography ?? false;
        store.promptLookupSpeculation = cfg.data.ai.prompt_lookup_speculation ?? true;
        store.autoRerunOnOptionChange = cfg.data.ai.auto_rerun_on_option_change ?? true;
      } else {
        applyTheme(
          { theme_mode: "dark", accent: "indigo", density: "comfortable" },
          { forceCompact: store.windowMode === "popup" },
        );
      }
      void refreshModelState();
      if (store.windowMode === "main") {
        void (async () => {
          const [trigRes, upRes] = await Promise.all([
            commands.getTriggerRuntimeInfo(),
            commands.getUpdateStatus(),
          ]);
          if (trigRes.status === "ok") {
            store.triggerInfo = trigRes.data;
          }
          if (upRes.status === "ok") {
            store.updateStatus = upRes.data;
          }
        })();
      }

      unlistenTheme = await listen<UiConfig>("ui_theme_changed", (event) => {
        applyUiConfig(event.payload);
      });

      unlistenInline = await listen<boolean>(
        "inline_replace_mode_changed",
        (event) => {
          store.inlineReplaceMode = event.payload;
        },
      );

      unlistenUpdate = await listen<UpdateStatus>("update_status", (event) => {
        store.updateStatus = event.payload;
        if (event.payload.status === "available") {
          store.updateBannerDismissed = false;
        }
      });

      if (store.windowMode === "popup") {
        // Show/focus : uniquement côté Rust (bridge) — pas de second show ici.
        unlistenTrigger = await listen<TriggerEvent>("trigger_fired", (event) => {
          store.onTrigger(event.payload);
          if (event.payload.is_preview) return;
          const text = event.payload.clipboard_text.trim();
          if (text.length === 0) return;
          if (store.activeTab === "translate") {
            void runTranslate();
          } else {
            void runCorrect();
          }
        });
      } else {
        void refreshCanReplace();
        unlistenTrigger = await listen<TriggerEvent>("trigger_fired", (event) => {
          store.canReplace = event.payload.origin.platform !== "unknown";
        });
        unlistenFocus = await win.listen("tauri://focus", () => {
          void refreshCanReplace();
        });
        unlistenDownload = await listen<ModelDownloadEvent>(
          "model_download",
          (event) => {
            const p = event.payload;
            switch (p.type) {
              case "started":
                downloadBusy = true;
                downloadPct = 0;
                downloadLabel = "Téléchargement…";
                break;
              case "progress": {
                downloadBusy = true;
                const total = p.total_bytes;
                const gotMo = Math.round(p.downloaded_bytes / (1024 * 1024));
                if (total && total > 0) {
                  const pct = Math.min(
                    100,
                    Math.round((p.downloaded_bytes / total) * 100),
                  );
                  const totalMo = Math.round(total / (1024 * 1024));
                  downloadPct = pct;
                  downloadLabel = `Téléchargement ${pct} % (${gotMo} / ${totalMo} Mo)`;
                } else {
                  downloadPct = null;
                  downloadLabel = `Téléchargement ${gotMo} Mo`;
                }
                break;
              }
              case "done":
                downloadBusy = false;
                downloadPct = null;
                downloadLabel = null;
                modelPath = p.path;
                void refreshModelState();
                break;
              case "error":
                downloadBusy = false;
                downloadPct = null;
                downloadLabel = null;
                store.errorMessage = formatError(p.error);
                break;
              default: {
                const _exhaustive: never = p;
                return _exhaustive;
              }
            }
          },
        );

        // Premier lancement / modèle absent : téléchargement auto (barre visible tant que busy).
        // Si le fichier GGUF est déjà là + hash OK, download_model émet Done immédiatement.
        if (!modelPath.trim()) {
          void onDownloadModel();
        }
      }

      unlistenInference = await listen<InferenceEvent>("inference", (event) => {
        store.onInference(event.payload);
        if (event.payload.type === "done") {
          void refreshDiff();
          if (store.historyEnabled && store.clipboardText.trim()) {
            const mode = store.activeTab === "translate" ? "translate" : "correct";
            void commands.saveHistoryEntry({
              id: `hist-${Date.now()}`,
              timestamp_ms: Date.now(),
              mode,
              source_text: store.clipboardText,
              result_text: event.payload.full_text,
            });
          }
          if (
            store.windowMode === "popup" &&
            store.inlineReplaceMode &&
            store.canReplace &&
            event.payload.full_text.trim()
          ) {
            void onEnter();
          }
        }
      });
    })();

    return () => {
      unlistenTrigger?.();
      unlistenInference?.();
      unlistenTheme?.();
      unlistenDownload?.();
      unlistenInline?.();
      unlistenFocus?.();
      unlistenUpdate?.();
      unlistenResized?.();
    };
  });

  async function runCorrect() {
    store.errorMessage = null;
    const result = await commands.correct(
      store.clipboardText,
      store.tone,
      store.context,
      store.activeCustomToneId ?? null,
    );
    if (result.status === "ok") {
      store.beginGeneration(result.data);
    } else {
      store.errorMessage = formatError(result.error);
    }
  }

  async function runTranslate() {
    store.errorMessage = null;
    const result = await commands.translate(
      store.clipboardText,
      store.targetLang,
    );
    if (result.status === "ok") {
      store.beginGeneration(result.data);
    } else {
      store.errorMessage = formatError(result.error);
    }
  }

  async function onEnter() {
    if (store.streaming || store.replacing) return;
    const textToApply =
      store.effectiveResultText || store.resultText || store.clipboardText;
    if (!textToApply.trim()) return;

    store.errorMessage = null;
    store.replacing = true;
    try {
      const result = await commands.applyReplacement(textToApply);
      if (result.status === "error") {
        store.errorMessage = formatError(result.error);
        if (store.windowMode === "popup") {
          try {
            await getCurrentWindow().show();
            await getCurrentWindow().setFocus();
          } catch {
            // best-effort
          }
        }
      }
    } finally {
      store.replacing = false;
    }
  }

  async function onCopy() {
    store.errorMessage = null;
    const text =
      store.effectiveResultText || store.resultText || store.clipboardText;
    const result = await commands.copyText(text);
    if (result.status === "ok") {
      store.showToast("Copié dans le presse-papiers");
    } else {
      store.errorMessage = formatError(result.error);
    }
  }

  async function onEscape() {
    if (store.streaming) {
      await commands.cancelInference();
    }
    const result = await commands.dismiss();
    if (result.status === "error") {
      store.errorMessage = formatError(result.error);
    }
  }

  async function onCancel() {
    const result = await commands.cancelInference();
    if (result.status === "error") {
      store.errorMessage = formatError(result.error);
    }
  }

  async function onDownloadModel() {
    store.errorMessage = null;
    downloadBusy = true;
    downloadPct = 0;
    downloadLabel = "Démarrage…";
    const result = await commands.downloadModel();
    if (result.status === "error") {
      downloadBusy = false;
      downloadPct = null;
      downloadLabel = null;
      store.errorMessage = formatError(result.error);
    }
  }

  function onKeydown(e: KeyboardEvent) {
    if (store.windowMode === "main") {
      if ((e.ctrlKey || e.metaKey) && e.key === "Enter" && store.activeTab !== "history") {
        e.preventDefault();
        if (!store.streaming && store.clipboardText.trim()) {
          if (store.activeTab === "translate") {
            void runTranslate();
          } else {
            void runCorrect();
          }
        }
      }
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "c") {
      const selected = window.getSelection()?.toString() ?? "";
      if (!selected) {
        e.preventDefault();
        void onCopy();
        return;
      }
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      if (!store.streaming && !store.replacing && store.canReplace) {
        void onEnter();
      }
    }
    if (e.key === "Escape") {
      e.preventDefault();
      void onEscape();
    }
  }

  async function dragWindow(e: MouseEvent) {
    if (e.button !== 0) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest("button, a, input, textarea, select")) return;
    await getCurrentWindow().startDragging();
  }

  async function minimizeWindow() {
    await getCurrentWindow().minimize();
  }

  async function toggleMaximize() {
    await getCurrentWindow().toggleMaximize();
  }

  async function hideMainWindow() {
    await getCurrentWindow().hide();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<main
  class={`relative flex h-full w-full flex-col bg-runa-bg text-runa-text ${
    useGnomeRoundedCorners ? "overflow-hidden rounded-xl border border-runa-border/80" : ""
  }`}
  class:main-window={store.windowMode === "main"}
>
  <AppHeader
    mode={store.windowMode}
    activeTab={store.activeTab}
    version={appVersion}
    updateAvailableVersion={store.windowMode === "main" ? updateAvailableVersion : null}
    onupdateclick={() => (store.updateBannerDismissed = false)}
    ontab={(tab) => (store.activeTab = tab)}
    ondrag={(e) => void dragWindow(e)}
    ondblclick={() => void toggleMaximize()}
    onminimize={() => void minimizeWindow()}
    onmaximize={() => void toggleMaximize()}
    onclose={() => void hideMainWindow()}
  >
    {#snippet children()}
      {#if store.windowMode === "main"}
        <AppearanceMenu
          {themeMode}
          {accent}
          {density}
          {customAccentHex}
          {fontFamily}
          gpuLayers={store.gpuLayers}
          inlineReplaceMode={store.inlineReplaceMode}
          {launchAtLogin}
          sequenceWindowMs={store.sequenceWindowMs}
          linuxEvdevOptIn={store.linuxEvdevOptIn}
          linuxPortalShortcut={store.linuxPortalShortcut}
          triggerInfo={store.triggerInfo}
          updateStatus={store.updateStatus}
          {appVersion}
          modelProfiles={store.modelProfiles}
          runtimeInfo={store.runtimeInfo}
          {downloadBusy}
          frenchTypography={store.frenchTypography}
          promptLookupSpeculation={store.promptLookupSpeculation}
          autoRerunOnOptionChange={store.autoRerunOnOptionChange}
          onchange={(next) => void persistTheme(next)}
          onGpuLayers={(l) => void onGpuLayers(l)}
          onInlineReplaceMode={(m) => void onInlineReplaceMode(m)}
          onLaunchAtLogin={(enabled) => void persistLaunchAtLogin(enabled)}
          onTriggerWindowMs={(ms) => void onTriggerWindowMs(ms)}
          onLinuxTriggerOptions={(evdev, shortcut) =>
            void onLinuxTriggerOptions(evdev, shortcut)}
          onCopyCommand={(text, label) => void onCopyCommand(text, label)}
          onCheckUpdate={() => void onCheckUpdate()}
          onInstallUpdate={() => void onInstallUpdate()}
          onSelectProfile={(p) => void onSelectProfile(p)}
          onDownloadProfile={(p) => void onDownloadProfile(p)}
          onAiPreferences={(prefs) => void onAiPreferences(prefs)}
        />
      {/if}
    {/snippet}
  </AppHeader>

  <div
    class="flex min-h-0 flex-1 flex-col p-4"
    class:pt-3={store.windowMode === "popup"}
  >
    {#if store.windowMode === "main"}
      <UpdateBanner
        status={store.updateStatus}
        dismissed={store.updateBannerDismissed}
        oninstall={() => void onInstallUpdate()}
        onretry={() => void onCheckUpdate()}
        ondismiss={() => (store.updateBannerDismissed = true)}
        oncopylink={(url) => void onCopyUpdateLink(url)}
      />
    {/if}

    {#if store.activeTab === "correct"}
      <ToneBar
        tone={store.tone}
        context={store.context}
        canRun={canRunAi}
        showShortcutHint={store.windowMode === "main"}
        ontone={(t) => {
          store.tone = t;
          maybeAutoRerun("correct");
        }}
        oncontext={(c) => {
          store.context = c;
          maybeAutoRerun("correct");
        }}
        oncustomtone={(id) => {
          store.activeCustomToneId = id;
          maybeAutoRerun("correct");
        }}
        onrun={() => void runCorrect()}
      />
    {:else if store.activeTab === "translate"}
      <LanguageBar
        target={store.targetLang}
        canRun={canRunAi}
        showShortcutHint={store.windowMode === "main"}
        onchange={(lang) => {
          store.targetLang = lang;
          maybeAutoRerun("translate");
        }}
        onrun={() => void runTranslate()}
      />
    {:else}
      <HistoryPanel
        onuse={(text) => {
          store.clipboardText = text;
          store.activeTab = "correct";
        }}
      />
    {/if}

    {#if store.activeTab !== "history"}
      {#if store.windowMode === "main"}
        {#if !modelPath.trim() || downloadBusy}
          <div
            class="mb-3 flex flex-wrap items-center gap-2 rounded-lg border border-runa-border bg-runa-panel px-3 py-2 text-xs"
          >
            <span class="text-runa-muted">Modèle local</span>
            <span class="min-w-0 flex-1 truncate text-runa-text" title={modelPath}>
              {modelPath || "non installé"}
            </span>
            {#if !downloadBusy}
              <button
                type="button"
                class="rounded-lg bg-runa-chip px-3 py-1.5 text-runa-text hover:bg-runa-chipHover focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent"
                onclick={() => void onDownloadModel()}
              >
                Télécharger le modèle
              </button>
            {/if}
            {#if downloadLabel}
              <div class="w-full space-y-1">
                <span class="block text-runa-muted">{downloadLabel}</span>
                {#if downloadPct !== null}
                  <div class="h-1.5 w-full overflow-hidden rounded-full bg-runa-chip">
                    <div
                      class="h-full bg-runa-accent transition-all duration-200"
                      style="width: {downloadPct}%"
                    ></div>
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        {/if}
        <div class="mb-1 flex items-center justify-between text-xs text-runa-muted">
          <label class="uppercase tracking-wider" for="source">Source</label>
          {#if store.clipboardText.trim()}
            <div class="flex items-center gap-2">
              <span class="text-[11px]">
                {store.clipboardText.trim().split(/\s+/).filter(Boolean).length} {store.clipboardText.trim().split(/\s+/).filter(Boolean).length > 1 ? "mots" : "mot"} · {store.clipboardText.length} car.
              </span>
              <button
                type="button"
                class="text-[11px] text-runa-muted hover:text-runa-text"
                onclick={() => { store.clipboardText = ""; store.resultText = ""; store.setDiff([]); }}
              >
                Effacer
              </button>
            </div>
          {/if}
        </div>
        <textarea
          id="source"
          class="mb-3 min-h-[120px] flex-none resize-y rounded-lg border border-runa-border bg-runa-panel p-3 text-sm leading-relaxed text-runa-text outline-none focus:border-runa-accent focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent"
          bind:value={store.clipboardText}
          placeholder="Saisissez ou collez un texte…"
        ></textarea>
      {/if}

      <ResultPanel
        showSource={store.windowMode === "popup"}
        hydrating={store.hydrating}
        sourceText={store.clipboardText}
        resultText={store.resultText}
        streaming={store.streaming}
        diff={store.diff}
        metrics={store.lastMetrics}
        onEffectiveText={(text) => (store.effectiveResultText = text)}
        onUseAsSource={store.windowMode === "main" ? useResultAsSource : undefined}
      />

      {#if store.errorMessage}
        <div
          class="mt-2 flex items-center justify-between gap-2 rounded-md border border-runa-danger/40 bg-runa-delete-bg/20 px-2.5 py-1.5 text-xs text-runa-danger"
          role="alert"
        >
          <span class="min-w-0 flex-1">{store.errorMessage}</span>
          <div class="flex shrink-0 items-center gap-1.5">
            {#if store.errorMessage.toLowerCase().includes("presse-papiers")}
              <button
                type="button"
                class="rounded bg-runa-chip px-2 py-0.5 text-[10px] text-runa-text hover:bg-runa-chipHover"
                onclick={() => void onCopy()}
              >
                Copier
              </button>
            {/if}
            <button
              type="button"
              class="text-runa-muted hover:text-runa-text"
              aria-label="Fermer l’erreur"
              onclick={() => (store.errorMessage = null)}
            >
              ✕
            </button>
          </div>
        </div>
      {/if}

      <ActionBar
        mode={store.windowMode}
        canReplace={store.canReplace}
        streaming={store.streaming}
        replacing={store.replacing}
        oncopy={() => void onCopy()}
        onreplace={() => void onEnter()}
        ondismiss={() => void onEscape()}
        oncancel={() => void onCancel()}
      />
    {/if}
  </div>

  {#if store.toastMessage}
    <div
      class="pointer-events-none absolute bottom-14 left-1/2 z-50 -translate-x-1/2 rounded-full border border-runa-border bg-runa-panel/95 px-3 py-1 text-[11px] font-medium text-runa-text shadow-md"
      role="status"
    >
      ✓ {store.toastMessage}
    </div>
  {/if}
</main>
