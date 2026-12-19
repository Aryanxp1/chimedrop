# Definition of Done

## Every change
- [ ] `scripts/check.sh` passes (fmt, clippy -D warnings, all tests, bench smoke).
- [ ] New behaviour has a test; a fixed bug has a regression test.
- [ ] No new `unwrap`/`expect`/`panic` on input paths; no new `unsafe` outside `chimedrop-wasm`.
- [ ] Limits come from `limits.rs`; no magic numbers on input paths.
- [ ] No message text in logs or reports.
- [ ] Commit is small, message `area: change`, pushed to `kalibilli` only.

## Submission
- [ ] README: one-line pitch, lane and why, 60-second demo, one-command tests, correctness
      bound, architecture, AI-use disclosure, limits, team.
- [ ] `cargo test --workspace` green on a fresh clone.
- [ ] `chimedrop bench` default run reports 0 wrong answers; numbers in README match it.
- [ ] Web UI works for all four personas (manual check list in `docs/DEMO.md`).
- [ ] `web/chimedrop.wasm` rebuilt from the current source.
- [ ] All commits dated inside the event window.
- [ ] Teammate review notes in the final report.
