# AGENTS.md — how an autonomous agent builds ChimeDrop (Sprint lane)

Read this first, then `docs/PLAN.md`, `docs/GUARDRAILS.md` and `docs/SCOPE.md`.

## Mission
One complete tool in one Rust file: a short message becomes a wind chime, and the chime
comes back as exactly that message or as a clear refusal. **Never a wrong answer.**

## Hard rules (Sprint)
1. **300 counted lines or fewer** in `src/main.rs`, as counted by `python3 sprint_count.py`
   (blank lines and comments are free; a line over 120 characters counts more than once).
2. **No minification.** Never chain statements, cram blocks or shorten names to game the
   counter; judges penalise it. `cargo fmt` with `rustfmt.toml` decides the layout.
3. **Rust standard library only.** `[dependencies]` stays empty.
4. **Tests are free but hold no app logic.** Everything the tool does lives in `src/main.rs`.
5. **No panics on input.** Bad text, files or flags give a sentence and an exit code.
6. **Every line written inside the event window** (Dec 18 18:00 UTC to Dec 21 18:00 UTC).
   No code copied from other projects or the internet.
7. **Push only to `kalibilli`.** Never push to `main`, never force-push, never merge.
8. `tests/check.sh` passes before every commit.

## The loop
1. Pick the next item in `docs/PLAN.md`; check its line cost against `docs/SCOPE.md`.
2. Write the failing test in `tests/chimedrop.rs` (fixed seeds for anything random).
3. Write the smallest readable code that passes.
4. Run `tests/check.sh` (fmt, clippy -D warnings, tests, line count, std only, width).
5. Review the diff with `.claude/agents/reviewer.md`.
6. Commit small (`area: change`), push to `kalibilli`, add one line to `docs/DEVLOG.md`.

## Commands
- `tests/check.sh` — the gate.
- `cargo test` — every test, including the never-wrong harness and the room simulation (about 40 s).
- `cargo test --release --test air -- --ignored --nocapture` — the room sweep table.
- `python3 sprint_count.py` — the official line counter.
- `cargo run --release -- encode|corrupt|decode ...` — the tool.

Definition of Done: `docs/DEFINITION_OF_DONE.md`.
