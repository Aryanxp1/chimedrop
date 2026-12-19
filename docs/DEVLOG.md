# Devlog
One line per loop: date (UTC), what changed, what was learned.
- 2026-12-19 17:10 UTC: core, CLI, wasm, web UI, serve built; 45 tests green; bench 2100 trials, 0 wrong. Learned: full-length window for preamble scoring gives a sharp sync peak; Instant::now panics on wasm32, so timings are skipped there; headless browser unavailable in the build box, so the UI was checked through its JS module in Node only.
- 2026-12-19 17:20 UTC: added room-echo and clock-drift damage (room level 300/300 exact) and a Node test for the browser module, wired into check.sh and CI. Security-auditor pass: every threat T1-T11 has a control and a test; no innerHTML in the page; unsafe only in chimedrop-wasm.
