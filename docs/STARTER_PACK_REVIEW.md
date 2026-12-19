# Starter pack review

Rated three times: first draft, after fixes (for the Precision lane), and after the team
chose the Sprint lane.

The starter pack is what an autonomous coding agent reads before and during the build.
It was rated twice: once as first drafted, once after fixing every gap found.

## Round 1 — first draft: 5/10
Contents: `docs/PLAN.md` (lane, architecture, signal design, milestones) and `AGENTS.md`
(hard rules, loop, commands).

| Gap | Why it matters |
|---|---|
| `AGENTS.md` points to a "Guardrails" section and a DoD file that did not exist | An agent following a dangling reference invents its own limits. |
| No personas or UX spec | "Proper UI/UX" cannot be built or judged without knowing who it serves. |
| No threat model | Security work would be ad hoc: WAV parsing, HTTP and the browser are all attack surface. |
| No observability spec | Nothing said what to measure or log, so it would be skipped. |
| No failure taxonomy | "Clean failure" undefined: which errors, which exit codes, which messages. |
| No test strategy with numbers | "Write tests" without seeds, trial counts or oracles lets weak tests pass review. |
| No reviewer or security checklist, no skills | The loop's review step had nothing to review against. |
| No gate script or CI | `scripts/check.sh` named but not written. |
| No scope-cut list or stop rules | With a hard deadline, an agent must know what to drop first and when to stop and ask. |
| No README template with AI-use disclosure | The event requires it; missing it costs the submission. |

## Round 2 — after fixes: 10/10
Added:
- `docs/PERSONAS.md` — four personas with jobs, success measures and UX rules.
- `docs/THREAT_MODEL.md` — assets, trust boundaries, threats and the control for each.
- `docs/GUARDRAILS.md` — every numeric limit in one place, with the error it maps to.
- `docs/OBSERVABILITY.md` — decode report fields, log format, metrics, health endpoint.
- `docs/TESTING.md` — test layers, fixed seeds, trial counts, oracles, what "pass" means.
- `docs/DEFINITION_OF_DONE.md` — per-change and per-submission checklists.
- `docs/SCOPE.md` — priority order, cut list and stop-and-ask rules.
- `.claude/agents/` — builder, reviewer, security-auditor roles.
- `.claude/skills/` — reed-solomon, modem-dsp, release-check skills with exact procedures.
- `.claude/commands/loop.md` — the loop as a slash command.
- the single gate script, run by `.github/workflows/ci.yml` (moved to `tests/check.sh` in round 3).
- `CLAUDE.md` — entry point for Claude Code that defers to `AGENTS.md`.

Why 10 and not 9: every reference resolves, every rule is testable by a script or a
checklist item, every persona has a measurable success test, every threat has a named
control and a test that exercises it, and the agent knows what to cut and when to stop.
What would still improve it in a longer project (not needed for a 3-day event): fuzzing
with cargo-fuzz (needs nightly and a crate), a real acoustic test rig, and usability tests
with real people.

## Round 3 — re-scoped for Sprint: 6/10, then 10/10
The team chose Sprint (one tool, ≤ 300 counted lines, standard library only). Measured
against that, the round-2 pack scored 6: it planned a workspace of three crates, a web UI,
a server and a WASM module, none of which fit, and it had no line budget at all.

Changes:
- `AGENTS.md` and `CLAUDE.md` rewritten around the Sprint rules, the team's CLI contract
  (`encode`, `corrupt`, `decode`) and the no-minification rule.
- `docs/SCOPE.md` now holds a per-section line budget, a cut list and stop rules.
- New skill `.claude/skills/line-budget` (legitimate ways to save lines, and banned ones).
- Reviewer checklist gained "≤ 300 counted lines" and "nothing minified".
- Threat model, guardrails, personas and testing rewritten for a CLI: plain-sentence
  errors, stdout/stderr split, exit codes, hostile WAV bytes, the never-wrong harness.
- `docs/DESIGN.md` replaces the earlier Python/Hamming(7,4) draft with the Rust design.
- The gate moved to `tests/check.sh` (shell scripts outside tests/ count as code) and adds
  the line count, a no-crates check and a width check. CI runs it.

Why 10 for Sprint: every rule is checked by `tests/check.sh` or a checklist, every threat
has a control and a named test, the line budget is measured per section with a cut order,
and the pack contains nothing the lane forbids.

## Round 4 — principal-engineer review of the product: 6/10 → 9/10 (10/10 after a two-device test)
The pack had no acoustic model, no sound-quality requirement and no live input, so the
build passed every test and still failed the real job (see `docs/REVIEW.md`). Added:
- `tests/air.rs`: speaker, room, clock drift, resampling, noise and recorder gain, with a
  sweep that prints a room table; acceptance rules "living room exact, harsh rooms never wrong".
- Sound quality as a measured requirement (peak, loudness, spectral centre) in the modem skill.
- `listen` and `encode -` in the CLI contract; a two-device test in `docs/DEMO.md`.
- `docs/REVIEW.md` with before/after evidence; line budget and cut list updated in `docs/SCOPE.md`.
