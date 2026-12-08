<script lang="ts">
  interface Props {
    mode: "popup" | "main";
    canReplace: boolean;
    streaming: boolean;
    replacing?: boolean;
    oncopy: () => void;
    onreplace: () => void;
    ondismiss?: () => void;
    oncancel?: () => void;
  }

  let {
    mode,
    canReplace,
    streaming,
    replacing = false,
    oncopy,
    onreplace,
    ondismiss,
    oncancel,
  }: Props = $props();

  let copied = $state(false);
  let replaced = $state(false);
  let copyTimeout: ReturnType<typeof setTimeout> | null = null;
  let replaceTimeout: ReturnType<typeof setTimeout> | null = null;

  function handleCopy() {
    oncopy();
    copied = true;
    if (copyTimeout) clearTimeout(copyTimeout);
    copyTimeout = setTimeout(() => {
      copied = false;
      copyTimeout = null;
    }, 1500);
  }

  function handleReplace() {
    if (!canReplace || streaming || replacing) return;
    onreplace();
    if (mode === "main") {
      replaced = true;
      if (replaceTimeout) clearTimeout(replaceTimeout);
      replaceTimeout = setTimeout(() => {
        replaced = false;
        replaceTimeout = null;
      }, 2000);
    }
  }
</script>

<footer class="mt-3 flex items-center justify-between gap-2 text-[11px] text-runa-muted">
  {#if mode === "popup"}
    <div class="flex items-center gap-1.5">
      <kbd class="rounded bg-runa-chip px-1.5 py-0.5 font-mono text-[10px] {streaming ? 'text-runa-muted opacity-50' : 'text-runa-text'}">↵ Entrée</kbd>
      <span class={streaming ? "opacity-50" : ""}>remplacer</span>
      <span class="opacity-40">·</span>
      <kbd class="rounded bg-runa-chip px-1.5 py-0.5 font-mono text-[10px] text-runa-text">Échap</kbd>
      <span>fermer</span>
    </div>
    <div class="flex gap-2">
      {#if streaming}
        <button
          type="button"
          class="rounded-lg bg-runa-chip px-3 py-1.5 text-xs text-runa-danger transition-colors hover:bg-runa-chipHover focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent"
          onclick={() => oncancel?.()}
        >
          Annuler
        </button>
      {/if}
      <button
        type="button"
        class="rounded-lg px-3 py-1.5 text-xs transition-all {copied
          ? 'bg-runa-accent text-runa-accent-fg font-medium'
          : 'bg-runa-chip text-runa-text hover:bg-runa-chipHover'} focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent"
        onclick={handleCopy}
      >
        {copied ? "✓ Copié !" : "Copier"}
      </button>
      <button
        type="button"
        class="rounded-lg px-3 py-1.5 text-xs transition-all focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent {canReplace && !streaming && !replacing
          ? 'bg-runa-accent text-runa-accent-fg hover:opacity-90'
          : 'bg-runa-chip text-runa-muted opacity-50 cursor-not-allowed'}"
        disabled={!canReplace || streaming || replacing}
        title={streaming
          ? "Génération en cours…"
          : replacing
            ? "Remplacement en cours…"
            : canReplace
              ? "Remplacer dans l’app d’origine (Entrée)"
              : "Aucune origine — utilisez Ctrl+C+C d’abord"}
        onclick={handleReplace}
      >
        {replacing ? "Remplacement…" : "Remplacer"}
      </button>
      <button
        type="button"
        class="rounded-lg bg-runa-chip px-3 py-1.5 text-xs text-runa-text transition-colors hover:bg-runa-chipHover focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent"
        onclick={() => ondismiss?.()}
      >
        Masquer
      </button>
    </div>
  {:else}
    <span>Fenêtre principale</span>
    <div class="flex gap-2">
      {#if streaming}
        <button
          type="button"
          class="rounded-lg bg-runa-chip px-3 py-1.5 text-xs text-runa-danger transition-colors hover:bg-runa-chipHover focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent"
          onclick={() => oncancel?.()}
        >
          Annuler
        </button>
      {/if}
      <button
        type="button"
        class="rounded-lg px-3 py-1.5 text-xs transition-all {copied
          ? 'bg-runa-accent text-runa-accent-fg font-medium'
          : 'bg-runa-chip text-runa-text hover:bg-runa-chipHover'} focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent"
        onclick={handleCopy}
      >
        {copied ? "✓ Copié !" : "Copier"}
      </button>
      <button
        type="button"
        class="rounded-lg px-3 py-1.5 text-xs transition-all focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent {canReplace && !streaming && !replacing
          ? 'bg-runa-accent text-runa-accent-fg hover:opacity-90'
          : 'bg-runa-chip text-runa-muted opacity-50 cursor-not-allowed'}"
        disabled={!canReplace || streaming || replacing}
        title={streaming
          ? "Génération en cours…"
          : replacing
            ? "Remplacement en cours…"
            : canReplace
              ? "Remplacer dans l’app d’origine"
              : "Aucune fenêtre cible — utilisez Ctrl+C+C d’abord"}
        onclick={handleReplace}
      >
        {replacing ? "Remplacement…" : replaced ? "✓ Remplacé !" : "Remplacer"}
      </button>
    </div>
  {/if}
</footer>
