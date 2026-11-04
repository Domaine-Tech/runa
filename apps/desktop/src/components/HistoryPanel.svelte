<script lang="ts">
  import { onMount } from "svelte";
  import { commands, type HistoryEntry } from "../lib/bindings";
  import { store } from "../lib/store.svelte";

  interface Props {
    onuse: (text: string) => void;
  }

  let { onuse }: Props = $props();

  let query = $state("");
  let busy = $state(false);

  async function reload() {
    busy = true;
    try {
      const res = await commands.getHistory();
      if (res.status === "ok") {
        store.historyEntries = res.data;
      }
    } finally {
      busy = false;
    }
  }

  async function toggleEnabled(enabled: boolean) {
    store.historyEnabled = enabled;
    await commands.setHistoryConfig({
      enabled,
      max_entries: 50,
    });
    if (enabled) {
      void reload();
    }
  }

  async function onClear() {
    await commands.clearHistory();
    store.historyEntries = [];
  }

  async function onCopy(text: string) {
    await commands.copyText(text);
  }

  onMount(() => {
    void reload();
  });

  const filteredEntries = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return store.historyEntries;
    return store.historyEntries.filter(
      (e) =>
        e.source_text.toLowerCase().includes(q) ||
        e.result_text.toLowerCase().includes(q) ||
        e.mode.toLowerCase().includes(q),
    );
  });

  function formatTime(ms: number): string {
    const d = new Date(ms);
    return `${d.toLocaleDateString()} ${d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`;
  }
</script>

<div class="flex h-full flex-col gap-2 overflow-hidden text-xs">
  <div class="flex flex-wrap items-center justify-between gap-2 border-b border-runa-border pb-2">
    <label class="flex cursor-pointer items-center gap-2 font-medium text-runa-text">
      <input
        type="checkbox"
        class="accent-runa-accent"
        checked={store.historyEnabled}
        onchange={(e) => toggleEnabled(e.currentTarget.checked)}
      />
      <span>Historique local (opt-in chiffré)</span>
    </label>

    {#if store.historyEnabled && store.historyEntries.length > 0}
      <button
        type="button"
        class="rounded-md bg-runa-chip px-2.5 py-1 text-runa-muted transition-colors hover:bg-runa-chipHover hover:text-runa-danger"
        onclick={onClear}
      >
        Vider l'historique
      </button>
    {/if}
  </div>

  {#if !store.historyEnabled}
    <div class="flex flex-1 flex-col items-center justify-center p-6 text-center text-runa-muted">
      <p class="font-medium text-runa-text">L'historique est désactivé par défaut</p>
      <p class="mt-1 max-w-sm text-[11px]">
        Pour préserver votre vie privée et vos données confidentielles, aucun texte n'est conservé.
        Cochez la case ci-dessus si vous souhaitez sauvegarder les 50 derniers résultats localement.
      </p>
    </div>
  {:else}
    <div class="flex items-center gap-2">
      <input
        type="text"
        placeholder="Rechercher dans l'historique…"
        class="flex-1 rounded-md border border-runa-border bg-runa-panel px-2.5 py-1 text-xs text-runa-text placeholder-runa-muted focus:border-runa-accent focus:outline-none"
        bind:value={query}
      />
      {#if busy}
        <span class="text-[10px] text-runa-muted">Chargement…</span>
      {/if}
    </div>

    {#if filteredEntries.length === 0}
      <div class="flex flex-1 items-center justify-center p-4 text-runa-muted">
        {#if query}
          Aucun résultat pour cette recherche.
        {:else}
          Aucune entrée pour le moment. Lancez une correction ou traduction.
        {/if}
      </div>
    {:else}
      <div class="flex-1 space-y-2 overflow-y-auto pr-1">
        {#each filteredEntries as entry (entry.id)}
          <div class="rounded-lg border border-runa-border bg-runa-panel p-2.5 transition-colors hover:border-runa-accent/40">
            <div class="mb-1.5 flex items-center justify-between text-[10px] text-runa-muted">
              <span class="font-semibold uppercase tracking-wider text-runa-accent">
                {entry.mode === "correct" ? "Correction" : "Traduction"}
              </span>
              <span>{formatTime(entry.timestamp_ms)}</span>
            </div>

            {#if entry.source_text}
              <div class="mb-1.5 rounded bg-runa-chip/40 p-1.5 text-[11px] text-runa-muted line-clamp-2">
                {entry.source_text}
              </div>
            {/if}

            <div class="text-xs text-runa-text line-clamp-3">
              {entry.result_text}
            </div>

            <div class="mt-2 flex items-center justify-end gap-1.5 border-t border-runa-border/60 pt-1.5">
              <button
                type="button"
                class="rounded px-2 py-0.5 text-[11px] text-runa-muted hover:bg-runa-chip hover:text-runa-text"
                onclick={() => onCopy(entry.result_text)}
              >
                Copier
              </button>
              <button
                type="button"
                class="rounded bg-runa-chip px-2 py-0.5 text-[11px] text-runa-text hover:bg-runa-chipHover hover:text-runa-accent"
                onclick={() => onuse(entry.result_text)}
              >
                Réutiliser
              </button>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</div>

