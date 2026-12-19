# Scope, priorities and stop rules

## Priority order (build top to bottom)
1. P0 Core codec: GF(16), RS, CRC, frame, modem, WAV, channel harness, tests.
2. P0 CLI: encode, decode, corrupt, bench.
3. P0 README with AI-use disclosure.
4. P1 Web UI via WASM: encode/play/download, decode from file.
5. P1 `serve` with security headers, health and metrics.
6. P2 Microphone decoding in the browser (experimental, labelled so).
7. P2 Errors-and-erasures retry pass; per-symbol timing re-tracking.

## Cut list (drop from the bottom if time runs short)
Timing re-tracking → mic decoding → metrics endpoint → erasures retry. Never cut tests,
limits, or the README.

## Stop and ask a human when
- The repo already contains a different lane choice or a conflicting design.
- A push to `kalibilli` is rejected (never work around it with another branch or force).
- A change would need a third-party crate or a network service.
- Two hours pass on one bug without progress: log it in `docs/DEVLOG.md`, cut, move on.
