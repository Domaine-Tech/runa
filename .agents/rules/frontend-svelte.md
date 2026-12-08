---
trigger: glob
globs: apps/desktop/src/**/*.{ts,svelte,css},apps/desktop/*.{json,js,ts}
---

# Règles Frontend Svelte 5 — Runa

- **Runes uniquement** : `$state`, `$derived`, `$effect` (en dernier recours), `$props`, `onclick={...}`, `{#snippet}` / `{@render}`. Jamais `$:` ni `export let` ni `on:click`.
- **Typage IPC unique** : importer exclusivement depuis `apps/desktop/src/lib/bindings.ts` (`tauri-specta`). Aucune interface IPC manuelle ; zéro `any` ; `tsconfig` strict (`noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`).
- **Thème** : utiliser les tokens CSS `runa.*` (`apps/desktop/src/theme/tokens.css`).
- **Qualité & Skills** : activer le skill `svelte-code-writer` (CLI `npx -y @sveltejs/mcp svelte-autofixer`) et `svelte-core-bestpractices` pour tout composant `.svelte` ou module `.svelte.ts`.
- **Vérification** : `cd apps/desktop && npm run check:ai` (et `npm run typecheck:ai` si TS modifié).
