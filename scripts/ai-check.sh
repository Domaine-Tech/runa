#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FAST=0
CLIPPY=0
NO_FRONTEND=0

for arg in "$@"; do
  case "$arg" in
    --fast) FAST=1 ;;
    --clippy) CLIPPY=1 ;;
    --no-frontend) NO_FRONTEND=1 ;;
    -h|--help)
      echo "Usage: ./scripts/ai-check.sh [--fast] [--clippy] [--no-frontend]"
      exit 0
      ;;
    *) echo "ERR | option inconnue: $arg" >&2; exit 1 ;;
  esac
done

run_quiet() {
  local label="$1"
  shift
  local tmp
  tmp="$(mktemp)"
  if "$@" >"$tmp" 2>&1; then
    rm -f "$tmp"
  else
    local code=$?
    echo "FAIL [$label]" >&2
    tail -n 40 "$tmp" >&2
    rm -f "$tmp"
    exit "$code"
  fi
}

PY_BIN="python3"
command -v python3 >/dev/null 2>&1 || PY_BIN="python"

run_quiet "harness" "$PY_BIN" "$ROOT/.agents/skills/harness-audit/scripts/check-harness.py" --strict
run_quiet "codebase-map" "$PY_BIN" "$ROOT/scripts/gen-codebase-map.py" --check
run_quiet "cargo-check" cargo check --workspace --locked --manifest-path "$ROOT/Cargo.toml"

if [[ "$FAST" -eq 0 ]]; then
  run_quiet "cargo-test" cargo test --workspace --locked --manifest-path "$ROOT/Cargo.toml"
fi

if [[ "$CLIPPY" -eq 1 ]]; then
  run_quiet "cargo-clippy" cargo clippy --workspace --locked --manifest-path "$ROOT/Cargo.toml"
fi

if [[ "$NO_FRONTEND" -eq 0 ]]; then
  run_quiet "frontend-check" npm --prefix "$ROOT/apps/desktop" run check:ai
fi

echo "OK (0 errors)"
