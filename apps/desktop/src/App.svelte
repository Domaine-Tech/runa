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
  import {
    commands,
    type AccentPreset,
    type InferenceEvent,
    type ModelDownloadEvent,
    type RunaError,
    type ThemeMode,
    type TriggerEvent,
    type UiConfig,
    type UiDensity,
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

  onMount(() => {
    let unlistenTrigger: (() => void) | undefined;
    let unlistenInference: (() => void) | undefined;
    let unlistenTheme: (() => void) | undefined;
    let unlistenDownload: (() => void) | undefined;
    let unlistenInline: (() => void) | undefined;
    let unlistenFocus: (() => void) | undefined;
    const win = getCurrentWindow();
    const label = win.label;
    store.windowMode = label === "main" ? "main" : "popup";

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
      } else {
        applyTheme(
          { theme_mode: "dark", accent: "indigo", density: "comfortable" },
          { forceCompact: store.windowMode === "popup" },
        );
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

      if (store.windowMode === "popup") {
        // Show/focus : uniquement côté Rust (bridge) — pas de second show ici.
        unlistenTrigger = await listen<TriggerEvent>("trigger_fired", (event) => {
          store.onTrigger(event.payload);
          // Preview (texte vide) : hydrate l'UI sans lancer l'inférence.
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
                downloadLabel = "Téléchargement…";
                break;
              case "progress": {
                downloadBusy = true;
                const total = p.total_bytes;
                if (total && total > 0) {
                  const pct = Math.min(
                    100,
                    Math.round((p.downloaded_bytes / total) * 100),
                  );
                  downloadLabel = `Téléchargement ${pct} %`;
                } else {
                  downloadLabel = `Téléchargement ${Math.round(p.downloaded_bytes / (1024 * 1024))} Mo`;
                }
                break;
              }
              case "done":
                downloadBusy = false;
                downloadLabel = null;
                modelPath = p.path;
                break;
              case "error":
                downloadBusy = false;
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
    const textToApply = store.resultText || store.clipboardText;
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
    const text = store.resultText || store.clipboardText;
    const result = await commands.copyText(text);
    if (result.status === "error") {
      store.errorMessage = formatError(result.error);
    }
  }

  async function onEscape() {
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
    downloadLabel = "Démarrage…";
    const result = await commands.downloadModel();
    if (result.status === "error") {
      downloadBusy = false;
      downloadLabel = null;
      store.errorMessage = formatError(result.error);
    }
  }

  function onKeydown(e: KeyboardEvent) {
    if (store.windowMode === "main") {
      return;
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
  class="flex h-full w-full flex-col bg-runa-bg text-runa-text"
  class:main-window={store.windowMode === "main"}
>
  <AppHeader
    mode={store.windowMode}
    activeTab={store.activeTab}
    version={appVersion}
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
          onchange={(next) => void persistTheme(next)}
          onGpuLayers={(l) => void onGpuLayers(l)}
          onInlineReplaceMode={(m) => void onInlineReplaceMode(m)}
          onLaunchAtLogin={(enabled) => void persistLaunchAtLogin(enabled)}
        />
      {/if}
    {/snippet}
  </AppHeader>

  <div
    class="flex min-h-0 flex-1 flex-col p-4"
    class:pt-3={store.windowMode === "popup"}
  >
    {#if store.activeTab === "correct"}
      <ToneBar
        tone={store.tone}
        context={store.context}
        ontone={(t) => (store.tone = t)}
        oncontext={(c) => (store.context = c)}
        onrun={() => void runCorrect()}
      />
    {:else if store.activeTab === "translate"}
      <LanguageBar
        target={store.targetLang}
        onchange={(lang) => (store.targetLang = lang)}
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
              <span class="w-full text-runa-muted">{downloadLabel}</span>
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
        sourceText={store.clipboardText}
        resultText={store.resultText}
        streaming={store.streaming}
        diff={store.diff}
      />

      {#if store.errorMessage}
        <p class="mt-2 text-xs text-runa-danger">{store.errorMessage}</p>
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
</main>
