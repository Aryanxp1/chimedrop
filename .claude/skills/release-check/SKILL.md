---
name: release-check
description: Final pre-submission procedure for ChimeDrop on the kalibilli branch.
---
1. Fresh clone of `kalibilli` into a temp dir; `cargo test --workspace` must pass there.
2. `scripts/check.sh` green.
3. `cargo run --release -p chimedrop-cli -- bench` → copy its numbers into README.
4. `scripts/build-web.sh`; confirm `web/chimedrop.wasm` changed only if source changed.
5. Walk `docs/DEMO.md` for all four personas.
6. `git log --format='%ad %s' --date=iso` — every commit inside the event window.
7. README has lane, AI-use disclosure, run commands, limits.
8. Write the final report: commits, test counts, bench numbers, what the teammate checks.
