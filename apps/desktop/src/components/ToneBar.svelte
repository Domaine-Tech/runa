<script lang="ts">
  import { commands, type CustomTone, type Tone, type WritingContext } from "../lib/bindings";
  import { store } from "../lib/store.svelte";
  import { CONTEXT_LABELS, TONE_LABELS } from "../lib/theme";

  interface Props {
    tone: Tone;
    context: WritingContext;
    ontone: (tone: Tone) => void;
    oncontext: (context: WritingContext) => void;
    onrun: () => void;
  }

  let { tone, context, ontone, oncontext, onrun }: Props = $props();

  const tones: Tone[] = ["faithful", "fluid", "formal", "concise"];
  const contexts: WritingContext[] = ["mail", "chat", "note"];

  let showAddModal = $state(false);
  let newLabel = $state("");
  let newInstructions = $state("");

  const chip = (active: boolean) =>
    `rounded-lg px-3 py-1 text-xs focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent ${
      active
        ? "bg-runa-accent text-runa-accent-fg"
        : "bg-runa-chip text-runa-muted hover:text-runa-text"
    }`;

  async function handleSaveTone() {
    if (!newLabel.trim() || !newInstructions.trim()) return;
    const toneToSave: CustomTone = {
      id: `custom-${Date.now()}`,
      label: newLabel.trim(),
      prompt_instructions: newInstructions.trim(),
    };
    const res = await commands.saveCustomTone(toneToSave);
    if (res.status === "ok") {
      store.customTones = res.data;
      store.activeCustomToneId = toneToSave.id;
    }
    newLabel = "";
    newInstructions = "";
    showAddModal = false;
  }

  async function handleDeleteTone(id: string, e: MouseEvent) {
    e.stopPropagation();
    const res = await commands.deleteCustomTone(id);
    if (res.status === "ok") {
      store.customTones = res.data;
      if (store.activeCustomToneId === id) {
        store.activeCustomToneId = null;
      }
    }
  }
</script>

<div class="mb-2 flex flex-col gap-1">
  <div class="flex flex-wrap items-center gap-1">
    {#each contexts as c (c)}
      <button type="button" class={chip(context === c)} onclick={() => oncontext(c)}>
        {CONTEXT_LABELS[c]}
      </button>
    {/each}
  </div>

  <div class="flex flex-wrap items-center gap-1">
    {#each tones as t (t)}
      <button
        type="button"
        class={chip(tone === t && store.activeCustomToneId === null)}
        onclick={() => {
          store.activeCustomToneId = null;
          ontone(t);
        }}
      >
        {TONE_LABELS[t]}
      </button>
    {/each}

    {#each store.customTones as ct (ct.id)}
      <div class="group inline-flex items-center rounded-lg {store.activeCustomToneId === ct.id ? 'bg-runa-accent text-runa-accent-fg' : 'bg-runa-chip text-runa-muted'}">
        <button
          type="button"
          class="rounded-l-lg px-2.5 py-1 text-xs focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent"
          onclick={() => {
            store.activeCustomToneId = store.activeCustomToneId === ct.id ? null : ct.id;
          }}
        >
          {ct.label}
        </button>
        <button
          type="button"
          class="rounded-r-lg px-1.5 py-1 text-[10px] opacity-60 transition-opacity hover:opacity-100 hover:text-runa-danger"
          title="Supprimer ce ton"
          onclick={(e) => handleDeleteTone(ct.id, e)}
        >
          ✕
        </button>
      </div>
    {/each}

    <button
      type="button"
      class="rounded-lg bg-runa-chip px-2 py-1 text-xs text-runa-muted hover:bg-runa-chipHover hover:text-runa-text"
      title="Créer un ton personnalisé"
      onclick={() => (showAddModal = !showAddModal)}
    >
      + Ton
    </button>

    <button
      type="button"
      class="ml-auto rounded-lg bg-runa-chip px-3 py-1 text-xs text-runa-text hover:bg-runa-chipHover focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-runa-accent"
      onclick={onrun}
    >
      Lancer
    </button>
  </div>

  {#if showAddModal}
    <div class="mt-2 rounded-lg border border-runa-border bg-runa-panel p-2.5 text-xs shadow-md">
      <div class="mb-1.5 flex items-center justify-between">
        <span class="font-semibold text-runa-text">Nouveau ton personnalisé</span>
        <button
          type="button"
          class="text-runa-muted hover:text-runa-text"
          onclick={() => (showAddModal = false)}
        >
          ✕
        </button>
      </div>
      <input
        type="text"
        placeholder="Nom (ex. Pédagogique, Empathique…)"
        class="mb-1.5 w-full rounded border border-runa-border bg-runa-chip px-2 py-1 text-runa-text placeholder-runa-muted focus:border-runa-accent focus:outline-none"
        bind:value={newLabel}
      />
      <textarea
        placeholder="Instructions de prompt (ex. Expliquer avec pédagogie et bienveillance…)"
        rows="2"
        class="mb-2 w-full rounded border border-runa-border bg-runa-chip px-2 py-1 text-runa-text placeholder-runa-muted focus:border-runa-accent focus:outline-none"
        bind:value={newInstructions}
      ></textarea>
      <div class="flex justify-end gap-1.5">
        <button
          type="button"
          class="rounded px-2.5 py-1 text-runa-muted hover:bg-runa-chip hover:text-runa-text"
          onclick={() => (showAddModal = false)}
        >
          Annuler
        </button>
        <button
          type="button"
          class="rounded bg-runa-accent px-3 py-1 text-runa-accent-fg hover:opacity-90"
          onclick={handleSaveTone}
        >
          Enregistrer
        </button>
      </div>
    </div>
  {/if}
</div>
