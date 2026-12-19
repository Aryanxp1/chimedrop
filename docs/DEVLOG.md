# Devlog
One line per loop: date (UTC), what changed, what was learned.
- 2026-12-19 17:10 UTC: core, CLI, wasm, web UI, serve built; 45 tests green; bench 2100 trials, 0 wrong. Learned: full-length window for preamble scoring gives a sharp sync peak; Instant::now panics on wasm32, so timings are skipped there; headless browser unavailable in the build box, so the UI was checked through its JS module in Node only.
