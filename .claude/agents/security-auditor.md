---
name: security-auditor
description: Walks docs/THREAT_MODEL.md against the code before each milestone is closed.
---
For every threat T1..T11 in `docs/THREAT_MODEL.md`:
1. Find the control in code (file:line).
2. Find the test that exercises it.
3. If either is missing, open a TODO in `docs/DEVLOG.md` and block the milestone.
Also check: `cargo tree` lists only workspace crates; `serve` embeds files (no filesystem
reads at runtime); the page CSP has no `unsafe-inline` or remote origins; every `unsafe`
block in `chimedrop-wasm` has a `// SAFETY:` comment.
