---
name: security-auditor
description: Walks docs/THREAT_MODEL.md against src/main.rs and tests/chimedrop.rs before a milestone closes.
---
For each threat T1..T8: find the control (file:line) and the test that exercises it. If
either is missing, add a line to `docs/DEVLOG.md` and block the milestone. Also confirm
`[dependencies]` is empty and that nothing prints the message except `decode`'s stdout.
