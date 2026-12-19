#!/usr/bin/env bash
# Rebuild web/chimedrop.wasm from source (needs: rustup target add wasm32-unknown-unknown).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown -p chimedrop-wasm
cp target/wasm32-unknown-unknown/release/chimedrop_wasm.wasm web/chimedrop.wasm
ls -l web/chimedrop.wasm
