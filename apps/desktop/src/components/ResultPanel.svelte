<script lang="ts">
  import type { DiffSpan } from "../lib/bindings";

  interface Props {
    showSource: boolean;
    sourceText: string;
    resultText: string;
    streaming: boolean;
    diff: DiffSpan[];
  }

  type DisplaySpan =
    | { kind: "equal"; text: string }
    | { kind: "change"; text: string; original: string };

  let { showSource, sourceText, resultText, streaming, diff }: Props = $props();

  let sectionEl = $state<HTMLElement | null>(null);

  $effect(() => {
    if (streaming && resultText && sectionEl) {
      sectionEl.scrollTop = sectionEl.scrollHeight;
    }
  });

  let displaySpans: DisplaySpan[] = $derived.by(() => {
    const spans: DisplaySpan[] = [];
    let i = 0;
    while (i < diff.length) {
      const span = diff[i];
      if (!span) break;
      if (span.kind === "equal") {
        spans.push({ kind: "equal", text: span.text });
        i += 1;
        continue;
      }
      if (span.kind === "delete") {
        const deletes: string[] = [];
        while (i < diff.length) {
          const del = diff[i];
          if (!del || del.kind !== "delete") break;
          deletes.push(del.text);
          i += 1;
        }
        const inserts: string[] = [];
        while (i < diff.length) {
          const ins = diff[i];
          if (!ins || ins.kind !== "insert") break;
          inserts.push(ins.text);
          i += 1;
        }
        if (inserts.length > 0) {
          spans.push({
            kind: "change",
            text: inserts.join(""),
            original: deletes.join(""),
          });
        }
        continue;
      }
      spans.push({ kind: "change", text: span.text, original: "" });
      i += 1;
    }
    return spans;
  });

  let showDiff = $derived(!streaming && diff.length > 0);
  let isWaitingFirstToken = $derived(streaming && !resultText.trim());
</script>

<section
  bind:this={sectionEl}
  class="min-h-0 flex-1 overflow-auto rounded-lg border border-runa-border bg-runa-panel p-3 text-sm leading-relaxed text-runa-text"
>
  {#if showSource}
    <p class="mb-2 text-xs uppercase tracking-wider text-runa-muted">Source</p>
    <p class="mb-4 whitespace-pre-wrap text-runa-muted">
      {sourceText || "Aucun texte"}
    </p>
  {/if}
  <div class="mb-2 flex items-center justify-between">
    <p class="text-xs uppercase tracking-wider text-runa-muted">
      Résultat{streaming ? "…" : ""}
    </p>
    {#if streaming}
      <span class="inline-flex items-center gap-1.5 text-[11px] text-runa-muted">
        <span class="relative flex h-1.5 w-1.5">
          <span class="absolute inline-flex h-full w-full animate-ping rounded-full bg-runa-accent opacity-75"></span>
          <span class="relative inline-flex h-1.5 w-1.5 rounded-full bg-runa-accent"></span>
        </span>
        {isWaitingFirstToken ? "Génération…" : "En cours…"}
      </span>
    {/if}
  </div>

  {#if isWaitingFirstToken}
    <div class="space-y-3 py-1" role="status" aria-label="Génération en cours">
      <div class="space-y-2" aria-hidden="true">
        <div class="h-3.5 w-11/12 animate-pulse rounded bg-runa-chip"></div>
        <div class="h-3.5 w-full animate-pulse rounded bg-runa-chip/80"></div>
        <div class="h-3.5 w-3/4 animate-pulse rounded bg-runa-chip/60"></div>
      </div>
    </div>
  {:else if showDiff}
    <p class="mb-3 whitespace-pre-wrap">
      {#each displaySpans as span, i (i)}
        {#if span.kind === "equal"}
          <span>{span.text}</span>
        {:else}
          <span
            class="cursor-help rounded bg-runa-insert-bg/60 text-runa-insert-fg"
            title={span.original || undefined}
            >{span.text}</span
          >
        {/if}
      {/each}
    </p>
  {:else if streaming}
    <p class="whitespace-pre-wrap">{resultText}<span
      class="inline-block h-3.5 w-1.5 ml-0.5 rounded-sm bg-runa-accent animate-pulse align-middle"
      aria-hidden="true"
    ></span></p>
  {:else}
    <p class="whitespace-pre-wrap">{resultText || "—"}</p>
  {/if}
</section>
