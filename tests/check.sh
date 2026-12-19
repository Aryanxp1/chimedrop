#!/usr/bin/env bash
# The one gate before every commit (test tooling only: no app logic lives here).
set -euo pipefail
cd "$(dirname "$0")/.."
echo "== fmt";    cargo fmt -- --check
echo "== clippy"; cargo clippy --all-targets -- -D warnings
echo "== test";   cargo test --quiet
echo "== sprint line count (must be <= 300)"; python3 sprint_count.py
echo "== std only (no crates)"
if cargo tree --prefix none -e normal,build,dev | grep -v '^chimedrop' | grep -q .; then echo "third-party crate found"; exit 1; fi
echo "== no line over 120 characters"
if awk 'length > 120 {print FILENAME": "FNR; f=1} END {exit !f}' src/main.rs; then exit 1; fi
echo "all checks passed"
