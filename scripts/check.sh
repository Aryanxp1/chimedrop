#!/usr/bin/env bash
# The one gate. Every commit must pass this.
set -euo pipefail
cd "$(dirname "$0")/.."
echo "== fmt";    cargo fmt --all -- --check
echo "== clippy"; cargo clippy --workspace --all-targets -- -D warnings
echo "== test";   cargo test --workspace --quiet
echo "== bench smoke"
cargo run --quiet --release -p chimedrop-cli -- bench --trials 200 --seed 7 --fail-on-wrong
echo "== web module"
if command -v node >/dev/null; then node scripts/test-web.mjs; else echo "node not found, skipped"; fi
echo "== deps (must be workspace only)"
if cargo tree --workspace --prefix none --edges normal,build,dev | grep -v '^chimedrop' | grep -q .; then
  echo "third-party crate found"; exit 1
fi
echo "all checks passed"
