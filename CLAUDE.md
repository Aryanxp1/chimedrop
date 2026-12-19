# CLAUDE.md

This repository is built by an autonomous agent. `AGENTS.md` is the source of truth;
read it first, then `docs/PLAN.md`, `docs/GUARDRAILS.md` and `docs/SCOPE.md`.

Claude Code specifics:
- Roles live in `.claude/agents/` (builder, reviewer, security-auditor).
- Procedures live in `.claude/skills/` (reed-solomon, modem-dsp, release-check).
- `/loop` (in `.claude/commands/loop.md`) runs one build iteration.
- The only gate is `scripts/check.sh`. Do not commit if it fails.
- Push to `kalibilli` only. Never force-push. Never merge.
