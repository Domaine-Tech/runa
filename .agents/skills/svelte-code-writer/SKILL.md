---
name: svelte-code-writer
description: Outils CLI @sveltejs/mcp pour consulter la doc Svelte 5 et valider les composants via svelte-autofixer à la demande.
---

# Svelte Code Writer (CLI on-demand)

Pas de serveur MCP permanent : utiliser le CLI `npx -y @sveltejs/mcp` uniquement lors de l'édition ou analyse de `.svelte` / `.svelte.ts`.

## Commandes

```bash
# 1. Lister les sections de doc Svelte 5
npx -y @sveltejs/mcp list-sections

# 2. Charger uniquement les sections utiles
npx -y @sveltejs/mcp get-documentation "$state,$derived,$effect"

# 3. Valider un composant Runa (version Svelte du projet : 5.17.0)
npx -y @sveltejs/mcp svelte-autofixer ./apps/desktop/src/components/ToneBar.svelte --svelte-version 5.17.0
```

> Sous bash, échapper `$` (`\$state`) pour les extraits inline.

## Règles Runa associées

- Types IPC depuis `apps/desktop/src/lib/bindings.ts` uniquement ; tokens `runa.*` ; zéro `any`.
- Vérification finale : `cd apps/desktop && npm run check:ai`.
