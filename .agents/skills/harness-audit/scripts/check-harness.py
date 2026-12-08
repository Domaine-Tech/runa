#!/usr/bin/env python3
"""Audit deterministe du harnais Antigravity (Token-FinOps & hygiene)."""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
VALID_TRIGGERS = {"glob", "model_decision", "manual", "always_on"}
LEGACY_PATHS = [
    ".cursor",
    ".cursorrules",
    ".windsurfrules",
    "CLAUDE.md",
    "GEMINI.md",
    ".continue",
    ".github/copilot-instructions.md",
    ".agents/workflows",
]
REQUIRED_AIIGNORE = [
    "Cargo.lock",
    "target/",
    "node_modules/",
    "*.gguf",
    ".env",
    "apps/desktop/src-tauri/gen/",
]
SKIP_WALK_DIRS = {".git", "target", "node_modules", "dist", "build", ".svelte-kit"}


def parse_frontmatter(path: Path) -> dict[str, str] | None:
    text = path.read_text(encoding="utf-8")
    lines = text.splitlines()
    if not lines or lines[0].strip() != "---":
        return None
    data: dict[str, str] = {}
    for line in lines[1:]:
        if line.strip() == "---":
            return data
        if ":" in line and not line.startswith((" ", "\t")):
            k, v = line.split(":", 1)
            data[k.strip()] = v.strip().strip('"').strip("'")
    return None


def est_tokens(path: Path) -> int:
    return (path.stat().st_size + 3) // 4


def check_semver_alignment() -> tuple[bool, str]:
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    m_cargo = re.search(r'(?m)^version\s*=\s*"([^"]+)"', cargo)
    pkg = json.loads((ROOT / "apps/desktop/package.json").read_text(encoding="utf-8"))
    tauri = json.loads(
        (ROOT / "apps/desktop/src-tauri/tauri.conf.json").read_text(encoding="utf-8")
    )
    v_cargo = m_cargo.group(1) if m_cargo else "?"
    v_pkg = str(pkg.get("version", "?"))
    v_tauri = str(tauri.get("version", "?"))
    ok = v_cargo == v_pkg == v_tauri and v_cargo != "?"
    return ok, f"{v_cargo} (Cargo={v_cargo}, npm={v_pkg}, tauri={v_tauri})"


def load_aiignore_patterns() -> list[str]:
    p = ROOT / ".aiignore"
    if not p.exists():
        return []
    out: list[str] = []
    for raw in p.read_text(encoding="utf-8").splitlines():
        s = raw.strip()
        if not s or s.startswith("#") or s.startswith("!"):
            continue
        out.append(s)
    return out


def is_ignored_by_aiignore(rel: str, patterns: list[str]) -> bool:
    rel_posix = rel.replace("\\", "/")
    name = rel_posix.rsplit("/", 1)[-1]
    for pat in patterns:
        if pat.endswith("/"):
            d = pat.rstrip("/")
            if rel_posix == d or rel_posix.startswith(d + "/") or f"/{d}/" in rel_posix:
                return True
        elif pat.startswith("*."):
            if name.endswith(pat[1:]):
                return True
        elif pat == "*-lock.*":
            if "-lock." in name:
                return True
        elif rel_posix == pat or name == pat:
            return True
    return False


def main() -> int:
    parser = argparse.ArgumentParser(description="Audit FinOps du harnais Runa")
    parser.add_argument("--strict", action="store_true", help="Echoue sur avertissements")
    args = parser.parse_args()

    errors: list[str] = []
    warnings: list[str] = []

    agents_md = ROOT / "AGENTS.md"
    if not agents_md.exists():
        errors.append("AGENTS.md manquant")
        agents_lines, agents_tok = 0, 0
    else:
        agents_lines = len(agents_md.read_text(encoding="utf-8").splitlines())
        agents_tok = est_tokens(agents_md)
        if agents_lines >= 90:
            errors.append(f"AGENTS.md trop long: {agents_lines} lignes (max < 90)")

    rules_dir = ROOT / ".agents/rules"
    rule_counts: dict[str, int] = {k: 0 for k in VALID_TRIGGERS}
    always_on_tok = 0
    if rules_dir.is_dir():
        for rule in sorted(rules_dir.glob("*.md")):
            fm = parse_frontmatter(rule)
            if not fm or "trigger" not in fm:
                errors.append(f"Frontmatter invalide: {rule.relative_to(ROOT)}")
                continue
            trig = fm["trigger"]
            if trig not in VALID_TRIGGERS:
                errors.append(f"Trigger inconnu '{trig}' dans {rule.name}")
                continue
            rule_counts[trig] += 1
            if trig == "always_on":
                always_on_tok += est_tokens(rule)
            if trig == "model_decision" and not fm.get("description"):
                errors.append(f"model_decision sans description: {rule.name}")
            if trig == "glob" and not fm.get("globs"):
                errors.append(f"glob sans champ globs: {rule.name}")
    else:
        errors.append(".agents/rules/ manquant")

    if rule_counts["always_on"] > 1:
        errors.append(f"Trop de regles always_on: {rule_counts['always_on']} (max 1)")
    elif rule_counts["always_on"] == 1:
        warnings.append("1 regle always_on active (0 recommande pour Runa)")

    perm_tok = agents_tok + always_on_tok
    if perm_tok >= 800:
        errors.append(f"Budget permanent depasse: ~{perm_tok} tok (cible < 800)")

    skills_dir = ROOT / ".agents/skills"
    skill_count = 0
    if skills_dir.is_dir():
        for sk in sorted(skills_dir.glob("*/SKILL.md")):
            skill_count += 1
            fm = parse_frontmatter(sk)
            if not fm or not fm.get("name") or not fm.get("description"):
                errors.append(f"Skill frontmatter incomplet: {sk.relative_to(ROOT)}")
                continue
            words = len(fm["description"].split())
            if words > 35:
                warnings.append(f"Skill {sk.parent.name}: description {words} mots (> 35)")
            s_lines = len(sk.read_text(encoding="utf-8").splitlines())
            if s_lines >= 100:
                warnings.append(f"Skill {sk.parent.name}: {s_lines} lignes (>= 100)")

    agents_count = len(list((ROOT / ".agents/agents").glob("*.md")))

    legacy_found = [p for p in LEGACY_PATHS if (ROOT / p).exists()]
    if legacy_found:
        errors.append("Reliquats IDE tiers detectes: " + ", ".join(legacy_found))

    aiignore_path = ROOT / ".aiignore"
    patterns = load_aiignore_patterns()
    if not aiignore_path.exists():
        errors.append(".aiignore manquant")
    else:
        raw_ai = aiignore_path.read_text(encoding="utf-8")
        missing_pat = [p for p in REQUIRED_AIIGNORE if p not in raw_ai]
        if missing_pat:
            errors.append(".aiignore incomplet, manque: " + ", ".join(missing_pat))

    heavy_unignored: list[str] = []
    for dirpath, dirnames, filenames in os.walk(ROOT):
        dirnames[:] = [d for d in dirnames if d not in SKIP_WALK_DIRS]
        for fname in filenames:
            f = Path(dirpath) / fname
            rel = f.relative_to(ROOT).as_posix()
            size = f.stat().st_size
            if size > 51200 and not is_ignored_by_aiignore(rel, patterns):
                heavy_unignored.append(f"{rel} ({size // 1024}KB)")
    if heavy_unignored:
        warnings.append("Gros fichiers >50KB hors .aiignore: " + ", ".join(heavy_unignored[:5]))

    large_sources: list[str] = []
    for base in ("crates", "apps/desktop/src", "apps/desktop/src-tauri/src"):
        bpath = ROOT / base
        if not bpath.is_dir():
            continue
        for f in bpath.rglob("*"):
            if f.is_file() and f.suffix in {".rs", ".ts", ".svelte", ".js", ".css"}:
                n = len(f.read_text(encoding="utf-8", errors="ignore").splitlines())
                if n > 400:
                    large_sources.append(f"{f.relative_to(ROOT).as_posix()}:{n}L")

    codebase_map = ROOT / "docs/CODEBASE_MAP.md"
    if not codebase_map.exists():
        warnings.append("docs/CODEBASE_MAP.md absent (executer scripts/gen-codebase-map.py)")
    else:
        cm_lines = len(codebase_map.read_text(encoding="utf-8").splitlines())
        if cm_lines >= 120:
            errors.append(f"docs/CODEBASE_MAP.md trop long: {cm_lines} lignes (max < 120)")

    semver_ok, semver_msg = check_semver_alignment()
    if not semver_ok:
        errors.append(f"SemVer desaligne: {semver_msg}")

    print(
        f"HARNESS AUDIT | AGENTS.md: {agents_lines}L (~{agents_tok} tok) | "
        f"always_on: {rule_counts['always_on']} (~{always_on_tok} tok) | "
        f"permanent: ~{perm_tok}/800 tok"
    )
    print(
        f"INVENTORY | rules: {sum(rule_counts.values())} "
        f"(glob={rule_counts['glob']}, model_decision={rule_counts['model_decision']}, "
        f"always_on={rule_counts['always_on']}) | agents: {agents_count} | skills: {skill_count}"
    )
    print(f"SEMVER | {semver_msg}")
    if large_sources:
        print("INFO | sources >400L (lire par plages): " + ", ".join(sorted(large_sources)))
    for w in warnings:
        print(f"WARN | {w}")
    for e in errors:
        print(f"ERR  | {e}")

    failed = bool(errors) or (args.strict and bool(warnings))
    print("STATUS | FAIL" if failed else "STATUS | OK")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
