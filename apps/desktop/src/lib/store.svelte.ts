import type {
  AiRuntimeInfo,
  CustomTone,
  DiffSpan,
  HistoryEntry,
  InferenceEvent,
  InferenceMetrics,
  Language,
  ModelProfileInfo,
  Tone,
  TriggerEvent,
  TriggerRuntimeInfo,
  UpdateStatus,
  WritingContext,
} from "./bindings";

export type TabId = "correct" | "translate" | "history";
export type WindowMode = "popup" | "main";

class RunaStore {
  clipboardText = $state("");
  resultText = $state("");
  effectiveResultText = $state("");
  streaming = $state(false);
  hydrating = $state(false);
  activeTab = $state<TabId>("correct");
  tone = $state<Tone>("faithful");
  context = $state<WritingContext>("general");
  targetLang = $state<Language>("auto");
  customTones = $state<CustomTone[]>([]);
  activeCustomToneId = $state<string | null>(null);
  historyEntries = $state<HistoryEntry[]>([]);
  historyEnabled = $state(false);
  gpuLayers = $state(-1);
  inlineReplaceMode = $state(false);
  frenchTypography = $state(false);
  promptLookupSpeculation = $state(true);
  autoRerunOnOptionChange = $state(true);
  sequenceWindowMs = $state(400);
  linuxEvdevOptIn = $state(false);
  linuxPortalShortcut = $state("CTRL+SHIFT+SPACE");
  triggerInfo = $state<TriggerRuntimeInfo | null>(null);
  updateStatus = $state<UpdateStatus>({ status: "idle" });
  updateBannerDismissed = $state(false);
  modelProfiles = $state<ModelProfileInfo[]>([]);
  runtimeInfo = $state<AiRuntimeInfo | null>(null);
  lastMetrics = $state<InferenceMetrics | null>(null);
  errorMessage = $state<string | null>(null);
  diff = $state<DiffSpan[]>([]);
  /** Filtre les événements inference de cette webview. */
  activeGenerationId = $state<number | null>(null);
  canReplace = $state(false);
  windowMode = $state<WindowMode>("popup");
  replacing = $state(false);
  toastMessage = $state<string | null>(null);
  private toastTimer: ReturnType<typeof setTimeout> | null = null;

  showToast(message: string, durationMs = 2200) {
    this.toastMessage = message;
    if (this.toastTimer) {
      clearTimeout(this.toastTimer);
    }
    this.toastTimer = setTimeout(() => {
      this.toastMessage = null;
      this.toastTimer = null;
    }, durationMs);
  }

  onTrigger(event: TriggerEvent) {
    if (event.is_preview) {
      this.hydrating = true;
      this.streaming = false;
      this.replacing = false;
      this.errorMessage = null;
      this.toastMessage = null;
      this.lastMetrics = null;
      this.diff = [];
      this.activeGenerationId = null;
      this.canReplace = event.origin.platform !== "unknown";
      return;
    }
    this.hydrating = false;
    this.clipboardText = event.clipboard_text;
    this.resultText = event.clipboard_text;
    this.effectiveResultText = event.clipboard_text;
    this.streaming = false;
    this.replacing = false;
    this.errorMessage = null;
    this.toastMessage = null;
    this.lastMetrics = null;
    this.diff = [];
    this.activeGenerationId = null;
    this.canReplace = event.origin.platform !== "unknown";
  }

  beginGeneration(id: number) {
    this.activeGenerationId = id;
    this.diff = [];
    this.lastMetrics = null;
  }

  onInference(event: InferenceEvent) {
    if (
      this.activeGenerationId !== null &&
      event.generation_id !== this.activeGenerationId
    ) {
      return;
    }

    switch (event.type) {
      case "started":
        this.streaming = true;
        this.resultText = "";
        this.effectiveResultText = "";
        this.errorMessage = null;
        this.lastMetrics = null;
        this.diff = [];
        break;
      case "token":
        this.resultText += event.text;
        this.effectiveResultText = this.resultText;
        break;
      case "done":
        this.streaming = false;
        this.resultText = event.full_text;
        this.effectiveResultText = event.full_text;
        this.lastMetrics = event.metrics ?? null;
        break;
      case "cancelled":
        this.streaming = false;
        break;
      case "error": {
        this.streaming = false;
        const err = event.error;
        this.errorMessage =
          err.kind === "cancelled" ? "annulé" : String(err.message);
        break;
      }
      default: {
        const _exhaustive: never = event;
        return _exhaustive;
      }
    }
  }

  setDiff(spans: DiffSpan[]) {
    this.diff = spans;
  }
}

export const store = new RunaStore();
