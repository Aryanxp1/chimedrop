# AGENTS.md — how an autonomous agent builds ChimeDrop

Read this file fully before touching code. `docs/PLAN.md` explains what and why.

## Mission
Exact message or clean failure. Never a wrong answer. Every change serves that promise,
then the personas in `docs/PERSONAS.md`.

## Hard rules
1. Push only to branch `kalibilli`. Never push to `main`, never force-push, never merge.
2. Every line of code is written inside the event window (Dec 18 18:00 UTC to Dec 21 18:00 UTC).
   Do not paste code from other projects or the internet.
3. No third-party crates. Rust standard library only. (Zero supply-chain surface is a feature.)
4. `chimedrop-core` keeps `#![forbid(unsafe_code)]`. Only `chimedrop-wasm` may use `unsafe`,
   and each `unsafe` block carries a `// SAFETY:` comment.
5. No `unwrap()`/`expect()`/`panic!` on input-dependent paths. Untrusted input (WAV bytes,
   text, HTTP requests) returns typed errors.
6. Every public function that handles untrusted input has a size limit from `docs/GUARDRAILS.md`.
7. `scripts/check.sh` must pass before every commit.

## The loop (repeat until Definition of Done)
1. **Pick** the next unchecked item in `docs/PLAN.md` milestones.
2. **Spec** it in one paragraph in the commit body: input, output, failure modes.
3. **Test first**: write the failing test (unit, round-trip or property with a fixed seed).
4. **Build** the smallest code that passes.
5. **Check**: `scripts/check.sh` (fmt, clippy -D warnings, tests, bench smoke).
6. **Review**: run the reviewer checklist in `.claude/agents/reviewer.md` on your own diff.
7. **Commit** small, with a message `area: what changed` and push to `kalibilli`.
8. **Log** what you learned in `docs/DEVLOG.md` (one line per loop).

## Commands
- `scripts/check.sh` — the one gate.
- `cargo test --workspace` — the one-command proof for judges.
- `cargo run -p chimedrop-cli -- bench --trials 2000` — adversarial harness.
- `scripts/build-web.sh` — rebuild `web/chimedrop.wasm`.
- `cargo run -p chimedrop-cli -- serve` — local UI at http://127.0.0.1:8787.

## Definition of Done
See `docs/DEFINITION_OF_DONE.md`.
