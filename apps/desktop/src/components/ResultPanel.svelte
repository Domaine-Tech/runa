<script lang="ts">
  import type { DiffSpan, InferenceMetrics } from "../lib/bindings";

  interface Props {
    showSource: boolean;
    hydrating?: boolean | undefined;
    sourceText: string;
    resultText: string;
    streaming: boolean;
    diff: DiffSpan[];
    metrics?: InferenceMetrics | null | undefined;
    onEffectiveText?: ((text: string) => void) | undefined;
    onUseAsSource?: (() => void) | undefined;
  }

  type DisplaySpan =
    | { id: number; kind: "equal"; text: string }
    | { id: number; kind: "change"; text: string; original: string }
    | { id: number; kind: "delete"; text: string; original: string };

  let {
    showSource,
    hydrating = false,
    sourceText,
    resultText,
    streaming,
    diff,
    metrics = null,
    onEffectiveText,
    onUseAsSource,
  }: Props = $props();

  let sectionEl = $state<HTMLElement | null>(null);
  let rawView = $state(false);
  let revertedState = $state<{ forDiff: DiffSpan[]; ids: number[] }>({
    forDiff: [],
    ids: [],
  });
  let revertedIds = $derived(revertedState.forDiff === diff ? revertedState.ids : []);

  $effect(() => {
    if (streaming && resultText && sectionEl) {
      sectionEl.scrollTop = sectionEl.scrollHeight;
    }
  });

  let displaySpans: DisplaySpan[] = $derived.by(() => {
    const spans: DisplaySpan[] = [];
    let i = 0;
    let nextId = 0;
    while (i < diff.length) {
      const span = diff[i];
      if (!span) break;
      if (span.kind === "equal") {
        spans.push({ id: nextId++, kind: "equal", text: span.text });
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
            id: nextId++,
            kind: "change",
            text: inserts.join(""),
            original: deletes.join(""),
          });
        } else if (deletes.length > 0) {
          spans.push({
            id: nextId++,
            kind: "delete",
            text: "",
            original: deletes.join(""),
          });
        }
        continue;
      }
      spans.push({ id: nextId++, kind: "change", text: span.text, original: "" });
      i += 1;
    }
    return spans;
  });

  let changeCount = $derived(
    displaySpans.filter((s) => s.kind !== "equal").length,
  );
  let showDiff = $derived(!streaming && !rawView && changeCount > 0);
  let isWaitingFirstToken = $derived(streaming && !resultText.trim());
  let isAlreadyClean = $derived(
    !streaming &&
      sourceText.trim().length > 0 &&
      resultText.trim().length > 0 &&
      sourceText.trim() === resultText.trim(),
  );

  let perfLabel = $derived.by(() => {
    if (!metrics || streaming) return null;
    if (metrics.from_cache) return "⚡ Cache · 0 ms";
    const dur =
      metrics.duration_ms < 1000
        ? `${metrics.duration_ms} ms`
        : `${(metrics.duration_ms / 1000).toFixed(1)} s`;
    const speed =
      metrics.tokens_per_sec > 0
        ? ` · ${Math.round(metrics.tokens_per_sec)} tok/s`
        : "";
    const hw = metrics.using_gpu ? "GPU" : "CPU";
    return `${dur}${speed} · ${hw}`;
  });

  function buildEffectiveText(reverted: number[]): string {
    return displaySpans
      .map((s) => {
        if (s.kind === "equal") return s.text;
        return reverted.includes(s.id) ? s.original : s.text;
      })
      .join("");
  }

  function toggleRevert(id: number) {
    const current = revertedState.forDiff === diff ? revertedState.ids : [];
    const next = current.includes(id)
      ? current.filter((item) => item !== id)
      : [...current, id];
    revertedState = { forDiff: diff, ids: next };
    onEffectiveText?.(buildEffectiveText(next));
  }
</script>

<section
  bind:this={sectionEl}
  class="min-h-0 flex-1 overflow-auto rounded-lg border border-runa-border bg-runa-panel p-3 text-sm leading-relaxed text-runa-text"
>
  {#if showSource}
    <div class="mb-3 border-b border-runa-border/50 pb-2">
      <p class="mb-1 text-xs uppercase tracking-wider text-runa-muted">Source</p>
      {#if hydrating && !sourceText}
        <div class="space-y-1.5 py-1" aria-label="Lecture du presse-papiers">
          <div class="h-3 w-4/5 animate-pulse rounded bg-runa-chip"></div>
          <p class="text-[11px] text-runa-muted">Lecture du presse-papiers…</p>
        </div>
      {:else}
        <p class="max-h-24 overflow-y-auto whitespace-pre-wrap text-runa-muted">
          {sourceText || "Aucun texte"}
        </p>
      {/if}
    </div>
  {/if}
  <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
    <div class="flex items-center gap-2">
      <p class="text-xs uppercase tracking-wider text-runa-muted">
        Résultat{streaming ? "…" : ""}
      </p>
      {#if isAlreadyClean}
        <span
          class="rounded bg-runa-insert-bg/50 px-1.5 py-0.5 text-[10px] font-medium text-runa-insert-fg"
        >
          ✓ Déjà correct
        </span>
      {:else if !streaming && changeCount > 0}
        <span class="rounded bg-runa-chip px-1.5 py-0.5 text-[10px] text-runa-muted">
          {changeCount} {changeCount > 1 ? "modifs" : "modif"}
        </span>
      {/if}
    </div>

    <div class="flex items-center gap-1.5">
      {#if perfLabel}
        <span class="text-[10px] tabular-nums text-runa-muted">{perfLabel}</span>
      {/if}
      {#if !streaming && changeCount > 0}
        <button
          type="button"
          class="rounded bg-runa-chip px-1.5 py-0.5 text-[10px] text-runa-muted transition-colors hover:bg-runa-chipHover hover:text-runa-text"
          onclick={() => (rawView = !rawView)}
        >
          {rawView ? "Diff" : "Brut"}
        </button>
      {/if}
      {#if !streaming && resultText.trim() && onUseAsSource}
        <button
          type="button"
          class="rounded bg-runa-chip px-1.5 py-0.5 text-[10px] text-runa-muted transition-colors hover:bg-runa-chipHover hover:text-runa-text"
          title="Réinjecter le résultat dans la source (ex. corriger puis traduire)"
          onclick={() => onUseAsSource?.()}
        >
          ⇄ Source
        </button>
      {/if}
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
    <p class="mb-2 whitespace-pre-wrap">
      {#each displaySpans as span (span.id)}
        {#if span.kind === "equal"}
          <span>{span.text}</span>
        {:else if span.kind === "delete"}
          {@const reverted = revertedIds.includes(span.id)}
          <button
            type="button"
            class="inline cursor-pointer rounded px-0.5 text-left transition-colors {reverted
              ? 'bg-runa-chip text-runa-text'
              : 'bg-runa-delete-bg/50 text-runa-delete-fg line-through'}"
            title={reverted ? "Restauré — cliquer pour supprimer" : "Supprimé — cliquer pour restaurer"}
            onclick={() => toggleRevert(span.id)}
          >{span.original}</button>
        {:else}
          {@const reverted = revertedIds.includes(span.id)}
          <button
            type="button"
            class="inline cursor-pointer rounded px-0.5 text-left transition-colors {reverted
              ? 'bg-runa-chip text-runa-muted line-through'
              : 'bg-runa-insert-bg/60 text-runa-insert-fg'}"
            title={reverted
              ? `Annulé (original conservé) — cliquer pour réappliquer « ${span.text} »`
              : span.original
                ? `Avant : « ${span.original} » — cliquer pour annuler`
                : "Ajout — cliquer pour annuler"}
            onclick={() => toggleRevert(span.id)}
          >{reverted ? span.original : span.text}</button>
        {/if}
      {/each}
    </p>
    <p class="text-[10px] text-runa-muted">
      Cliquez sur une modification pour l’annuler ou la restaurer individuellement.
    </p>
  {:else if streaming}
    <p class="whitespace-pre-wrap">{resultText}<span
      class="ml-0.5 inline-block h-3.5 w-1.5 animate-pulse rounded-sm bg-runa-accent align-middle"
      aria-hidden="true"
    ></span></p>
  {:else}
    <p class="whitespace-pre-wrap">{buildEffectiveText(revertedIds) || resultText || "—"}</p>
  {/if}
</section>
