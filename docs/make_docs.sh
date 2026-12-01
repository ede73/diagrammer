#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

if [ ! -x "./diagrammer" ]; then
  echo "[make_docs] Building native ./diagrammer binary first..."
  cargo build --release -p diagrammer-core
fi

python3 scripts/generate_docs.py
echo "[make_docs] Done! Docs and SVGs are 100% up to date."

