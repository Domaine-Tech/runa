<script lang="ts">
  import type { Language } from "../lib/bindings";

  interface Props {
    target: Language;
    canRun?: boolean | undefined;
    showShortcutHint?: boolean | undefined;
    onchange: (lang: Language) => void;
    onrun: () => void;
  }

  let {
    target,
    canRun = true,
    showShortcutHint = false,
    onchange,
    onrun,
  }: Props = $props();

  const languages: { id: Language; label: string }[] = [
    { id: "auto", label: "Auto" },
    { id: "fr", label: "FR" },
    { id: "en", label: "EN" },
    { id: "es", label: "ES" },
    { id: "de", label: "DE" },
    { id: "it", label: "IT" },
    { id: "pt", label: "PT" },
    { id: "ja", label: "JA" },
  ];
</script>

<div class="mb-2 flex flex-wrap items-center gap-1">
  {#each languages as lang}
    <button
      type="button"
      class="rounded-lg px-2.5 py-1 text-xs focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent {target ===
      lang.id
        ? 'bg-runa-accent text-runa-accent-fg'
        : 'bg-runa-chip text-runa-muted'}"
      onclick={() => onchange(lang.id)}
    >
      {lang.label}
    </button>
  {/each}
  <button
    type="button"
    disabled={!canRun}
    class="ml-auto inline-flex items-center gap-1.5 rounded-lg bg-runa-chip px-3 py-1 text-xs text-runa-text transition-colors hover:bg-runa-chipHover disabled:cursor-not-allowed disabled:opacity-45 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent"
    onclick={onrun}
  >
    <span>Traduire</span>
    {#if showShortcutHint}
      <kbd class="rounded bg-runa-panel/80 px-1 py-0.5 font-mono text-[9px] text-runa-muted">Ctrl+↵</kbd>
    {/if}
  </button>
</div>
