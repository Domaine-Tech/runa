#!/usr/bin/env python3
"""Genere ou verifie docs/CODEBASE_MAP.md (< 120 lignes, deterministe)."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "docs" / "CODEBASE_MAP.md"

MODULE_ROLES = [
    ("crates/shared-types/src/", "DTO, events IPC (`specta::Type`), `RunaError`, config, modeles domaine"),
    ("crates/shared-utils/src/", "Helpers uniques : `SequenceDetector`, diff, hash blake3, langue, config, logs"),
    ("crates/platform-engine/src/", "Ports OS (`ClipboardWatcher`, `WindowFocus`, `TextInjector`, `TriggerEngine`) + win/linux/macos"),
    ("crates/ai-engine/src/", "Trait `LocalAiEngine`, prompts, worker LLM dedie (`llama-cpp-2` sous feature `llama`)"),
    ("apps/desktop/src-tauri/src/", "Composition root unique Tauri v2, commandes IPC, `tauri-specta`, updater, model download"),
    ("apps/desktop/src/", "UI Svelte 5 (runes) + Tailwind (`runa.*` tokens) + `lib/bindings.ts`"),
    ("scripts/", "Dev watch (`dev.ps1`, `dev.sh`), checks silencieux (`ai-check.*`), release (`prepare_version.py`), map"),
    ("docs/", "Architecture, OS, IA, standards, commandes, ADR (`docs/adr/`), produit (`docs/product/`)"),
    (".agents/", "Harnais Antigravity : `rules/` (5), `agents/` (7), `skills/` (4), `STATE.md` (local)"),
]


def list_entries(rel_dir: str, suffixes: tuple[str, ...]) -> str:
    d = ROOT / rel_dir
    if not d.is_dir():
        return "-"
    items: list[str] = []
    for p in sorted(d.iterdir(), key=lambda x: x.name.lower()):
        if (p.name.startswith(".") and p.name != ".agents") or p.name == "STATE.md":
            continue
        if p.is_dir():
            items.append(f"`{p.name}/`")
        elif p.suffix in suffixes:
            items.append(f"`{p.name}`")
    return ", ".join(items) if items else "-"


def build_map() -> str:
    lines: list[str] = [
        "# Codebase Map — Runa",
        "",
        "> **TL;DR** : Index ultra-compact (< 120 lignes) pour localiser un module avant toute lecture. Régénérer via `python scripts/gen-codebase-map.py` après ajout/suppression de module public.",
        "",
        "## Modules & Responsabilités",
        "",
        "| Dossier | Rôle (1 ligne) | Entrées / Fichiers clés |",
        "| --- | --- | --- |",
    ]

    entries_spec = {
        "crates/shared-types/src/": (".rs",),
        "crates/shared-utils/src/": (".rs",),
        "crates/platform-engine/src/": (".rs",),
        "crates/ai-engine/src/": (".rs",),
        "apps/desktop/src-tauri/src/": (".rs",),
        "apps/desktop/src/": (".ts", ".svelte", ".css"),
        "scripts/": (".ps1", ".sh", ".py"),
        "docs/": (".md",),
        ".agents/": (".md",),
    }

    for folder, role in MODULE_ROLES:
        suffixes = entries_spec[folder]
        found = list_entries(folder, suffixes)
        lines.append(f"| `{folder}` | {role} | {found} |")

    lines.extend(
        [
            "",
            "## Points d'entrée & Composants UI",
            "",
            f"- **Composants Svelte** (`apps/desktop/src/components/`): {list_entries('apps/desktop/src/components', ('.svelte',))}",
            f"- **Lib TS** (`apps/desktop/src/lib/`): {list_entries('apps/desktop/src/lib', ('.ts',))}",
            f"- **Adapters Linux** (`crates/platform-engine/src/linux/`): {list_entries('crates/platform-engine/src/linux', ('.rs',))}",
            f"- **Adapters Windows** (`crates/platform-engine/src/windows/`): {list_entries('crates/platform-engine/src/windows', ('.rs',))}",
            f"- **Produit & Sprints** (`docs/product/`): {list_entries('docs/product', ('.md',))}",
            f"- **CI / Workflows** (`.github/workflows/`): {list_entries('.github/workflows', ('.yml', '.yaml'))}",
            "",
            "## Fichiers > 400 lignes (lire par plages `StartLine`/`EndLine`)",
            "",
        ]
    )

    large: list[str] = []
    for base in ("crates", "apps/desktop/src", "apps/desktop/src-tauri/src"):
        bpath = ROOT / base
        if not bpath.is_dir():
            continue
        for f in sorted(bpath.rglob("*"), key=lambda x: x.as_posix().lower()):
            if f.is_file() and f.suffix in {".rs", ".ts", ".svelte", ".js", ".css"}:
                n = len(f.read_text(encoding="utf-8", errors="ignore").splitlines())
                if n > 400:
                    large.append(f"- `{f.relative_to(ROOT).as_posix()}` ({n} lignes)")
    lines.extend(large if large else ["- Aucun"])
    lines.append("")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description="Genere ou verifie docs/CODEBASE_MAP.md")
    parser.add_argument("--check", action="store_true", help="Verifie sans ecrire")
    args = parser.parse_args()

    rendered = build_map()
    line_count = len(rendered.splitlines())
    if line_count >= 120:
        print(f"ERR  | CODEBASE_MAP.md depasse 120 lignes ({line_count})", file=sys.stderr)
        return 1

    if args.check:
        if not TARGET.exists():
            print("ERR  | docs/CODEBASE_MAP.md absent", file=sys.stderr)
            return 1
        current = TARGET.read_text(encoding="utf-8")
        if current != rendered:
            print("ERR  | docs/CODEBASE_MAP.md desynchronise (executer python scripts/gen-codebase-map.py)", file=sys.stderr)
            return 1
        print(f"OK (CODEBASE_MAP.md: {line_count} lines)")
        return 0

    TARGET.write_text(rendered, encoding="utf-8", newline="\n")
    print(f"OK (wrote docs/CODEBASE_MAP.md: {line_count} lines)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
