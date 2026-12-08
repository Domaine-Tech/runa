---
name: svelte-core-bestpractices
description: Bonnes pratiques Svelte 5 runes ($state, $derived, $props, snippets, onclick) et invariants frontend Runa.
---

# Svelte 5 Best Practices — Runa

## Runes & Réactivité

- `$state` uniquement pour les variables réactives ; `$state.raw` pour gros objets réassignés sans mutation profonde.
- `$derived` (ou `$derived.by`) pour toute valeur calculée — jamais `$effect` pour dériver un état.
- `$effect` en dernier recours uniquement (`{@attach ...}` pour libs DOM, handlers pour interactions, `$inspect` en debug).
- `$props()` : traiter les props comme réactives (`$derived` si calcul dépendant).
- Événements : `onclick={...}` (pas `on:click`) ; `<svelte:window>` / `<svelte:document>` pour listeners globaux.
- Composition : `{#snippet ...}` / `{@render ...}` (pas de slots) ; `{#each}` toujours avec clé unique (pas l'index).

## Interdits legacy

- Pas de `$:`, `export let`, `on:click`, `<slot>`, ni stores legacy là où une classe avec champs `$state` suffit.
- Références détaillées à la demande dans [references/](./references/) (`attach.md`, `bind.md`, `each.md`, `snippet.md`, `svelte-reactivity.md`, etc.).

## Spécifique Runa

- Composants dans `apps/desktop/src/components/` ; tokens CSS `runa.*` ; types IPC dans `apps/desktop/src/lib/bindings.ts` ; zéro `any`.
