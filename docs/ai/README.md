# Harnais IA Antigravity — Runa

> **TL;DR** : Source de vérité opérationnelle dans `AGENTS.md` + `.agents/` (divulgation progressive, 0 règle `always_on` superflue). Les reliquats multi-IDE ont été supprimés pour éviter la dérive et la surconsommation de tokens.

## Architecture du harnais

```text
AGENTS.md (racine immuable < 90L)
  ├── .aiignore                    # Bouclier lockfiles, target/, gen/, .gguf, .env*
  ├── .agents/rules/               # 4 règles glob + 1 model_decision (0 always_on)
  ├── .agents/agents/              # 7 sous-agents isolés (retour < 250 tokens)
  ├── .agents/skills/              # orchestrate, harness-audit, svelte-*
  └── .agents/STATE.md             # Mémoire inter-sessions (ignorée par git)
```

## Où éditer ?

| Besoin | Cible |
| --- | --- |
| Invariant global critique | [`AGENTS.md`](../../AGENTS.md) (rester < 90 lignes) |
| Règle ciblée Rust / UI / OS / CI / Produit | [`.agents/rules/`](../../.agents/rules/) |
| Détail des invariants métier | [`RULES.md`](./RULES.md) |
| Prompts Mode Plan (`fait prompt N`) | [`PROMPTS.md`](./PROMPTS.md) |
| Planification versions / sprints / backlog | [`docs/product/`](../product/) |
| Audit FinOps du harnais | `bash .agents/skills/harness-audit/scripts/audit-tokens.sh --strict` |
