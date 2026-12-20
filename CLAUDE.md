# CLAUDE.md — ChimeDrop (CodeOlympics Winter 2026, Sprint)

`AGENTS.md` is the source of truth. Claude Code specifics:
- Roles: `.claude/agents/` (builder, reviewer, security-auditor).
- Procedures: `.claude/skills/` (reed-solomon, modem-dsp, line-budget, release-check).
- `/loop` (`.claude/commands/loop.md`) runs one build iteration.
- Gate: `tests/check.sh`. Push to `kalibilli` only.

## CLI contract (shared with the team)
- `chimedrop encode <text> <out.wav>`: 16-bit mono PCM chime at 44.1 kHz.
  Fails cleanly (exit 2, one sentence on stderr) on a message over 120 bytes.
- `chimedrop corrupt <in.wav> <out.wav> [--noise 0.15] [--clip 0.7] [--delay 0.25] [--seed 42]`:
  Gaussian noise (std dev, full scale = 1), hard clipping at a fraction of the peak, a late
  start in seconds, a seed for repeatable damage.
- `chimedrop encode <text> -`: the same WAV on stdout, for piping to a player.
- `chimedrop listen <rate>`: decode live raw 16-bit mono PCM from stdin.
- `chimedrop decode <in.wav>`: exact text on stdout and a one-line report on stderr, exit 0;
  or a refusal sentence on stderr, nothing on stdout, exit 1. **Never corrupted text.**
- Exit codes: 0 ok, 1 refused, 2 usage, 3 file problem.

Design: `docs/DESIGN.md`. Line budget: `docs/SCOPE.md`.
