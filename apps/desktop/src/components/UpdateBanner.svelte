<script lang="ts">
  import type { UpdateStatus } from "../lib/bindings";

  interface Props {
    status: UpdateStatus;
    dismissed: boolean;
    oninstall: () => void;
    onretry: () => void;
    ondismiss: () => void;
    oncopylink: (url: string) => void;
  }

  let {
    status,
    dismissed,
    oninstall,
    onretry,
    ondismiss,
    oncopylink,
  }: Props = $props();

  let showNotes = $state(false);

  let downloadPct = $derived.by(() => {
    if (status.status !== "downloading") return null;
    if (!status.total_bytes || status.total_bytes <= 0) return null;
    return Math.min(
      100,
      Math.round((status.downloaded_bytes / status.total_bytes) * 100),
    );
  });

  let downloadLabel = $derived.by(() => {
    if (status.status !== "downloading") return "";
    const gotMo = (status.downloaded_bytes / (1024 * 1024)).toFixed(1);
    if (status.total_bytes && status.total_bytes > 0) {
      const totalMo = (status.total_bytes / (1024 * 1024)).toFixed(1);
      return `Téléchargement v${status.version} — ${downloadPct ?? 0} % (${gotMo} / ${totalMo} Mo)`;
    }
    return `Téléchargement v${status.version} — ${gotMo} Mo`;
  });

  let visible = $derived(
    (status.status === "available" && !dismissed) ||
      status.status === "downloading" ||
      status.status === "installing" ||
      status.status === "error",
  );
</script>

{#if visible}
  <div
    class="mb-3 rounded-lg border px-3 py-2 text-xs {status.status === 'error'
      ? 'border-runa-danger/50 bg-runa-delete-bg/20'
      : 'border-runa-accent/40 bg-runa-panel'}"
    role="status"
  >
    {#if status.status === "available"}
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <span
            class="rounded bg-runa-accent px-1.5 py-0.5 text-[10px] font-semibold text-runa-accent-fg"
          >
            v{status.version}
          </span>
          <span class="font-medium text-runa-text">
            Mise à jour disponible
          </span>
          <span class="text-runa-muted">
            (actuelle v{status.current_version})
          </span>
          {#if status.notes?.trim()}
            <button
              type="button"
              class="rounded bg-runa-chip px-1.5 py-0.5 text-[10px] text-runa-muted hover:bg-runa-chipHover hover:text-runa-text"
              onclick={() => (showNotes = !showNotes)}
            >
              {showNotes ? "Masquer notes" : "Notes"}
            </button>
          {/if}
        </div>
        <div class="flex items-center gap-1.5">
          <button
            type="button"
            class="rounded-md bg-runa-chip px-2.5 py-1 text-runa-muted hover:bg-runa-chipHover hover:text-runa-text"
            onclick={ondismiss}
          >
            Plus tard
          </button>
          {#if status.auto_install_supported !== false}
            <button
              type="button"
              class="rounded-md bg-runa-accent px-2.5 py-1 font-medium text-runa-accent-fg hover:opacity-90"
              onclick={oninstall}
            >
              Installer et redémarrer
            </button>
          {:else}
            <button
              type="button"
              class="rounded-md bg-runa-accent px-2.5 py-1 font-medium text-runa-accent-fg hover:opacity-90"
              onclick={() => oncopylink(status.release_url)}
            >
              Copier lien v{status.version}
            </button>
          {/if}
        </div>
      </div>
      {#if status.auto_install_supported === false && status.manual_install_hint}
        <p class="mt-1.5 text-[11px] text-runa-muted">
          {status.manual_install_hint}
        </p>
      {/if}
      {#if showNotes && status.notes?.trim()}
        <p
          class="mt-2 max-h-24 overflow-y-auto whitespace-pre-wrap rounded border border-runa-border/70 bg-runa-bg/50 p-2 text-[11px] text-runa-muted"
        >
          {status.notes}
        </p>
      {/if}
    {:else if status.status === "downloading"}
      <div class="space-y-1.5">
        <div class="flex items-center justify-between gap-2">
          <span class="font-medium text-runa-text">{downloadLabel}</span>
        </div>
        <div class="h-1.5 w-full overflow-hidden rounded-full bg-runa-chip">
          {#if downloadPct !== null}
            <div
              class="h-full bg-runa-accent transition-all duration-150"
              style="width: {downloadPct}%"
            ></div>
          {:else}
            <div class="h-full w-1/3 animate-pulse bg-runa-accent"></div>
          {/if}
        </div>
      </div>
    {:else if status.status === "installing"}
      <div class="flex items-center gap-2 text-runa-text">
        <span class="relative flex h-2 w-2">
          <span
            class="absolute inline-flex h-full w-full animate-ping rounded-full bg-runa-accent opacity-75"
          ></span>
          <span class="relative inline-flex h-2 w-2 rounded-full bg-runa-accent"></span>
        </span>
        <span>Installation de la v{status.version} et redémarrage en cours…</span>
      </div>
    {:else if status.status === "error"}
      <div class="flex flex-wrap items-center justify-between gap-2">
        <p class="min-w-0 flex-1 text-runa-danger">{status.message}</p>
        <div class="flex items-center gap-1.5">
          <button
            type="button"
            class="rounded-md bg-runa-chip px-2 py-1 text-runa-text hover:bg-runa-chipHover"
            onclick={() => oncopylink(status.release_url)}
          >
            Copier le lien GitHub
          </button>
          <button
            type="button"
            class="rounded-md bg-runa-accent px-2.5 py-1 text-runa-accent-fg hover:opacity-90"
            onclick={onretry}
          >
            Réessayer
          </button>
          <button
            type="button"
            class="rounded-md px-1.5 py-1 text-runa-muted hover:text-runa-text"
            aria-label="Fermer"
            onclick={ondismiss}
          >
            ✕
          </button>
        </div>
      </div>
    {/if}
  </div>
{/if}
