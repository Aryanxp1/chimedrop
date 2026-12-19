---
name: release-check
description: Final pre-submission procedure for ChimeDrop (Sprint) on the kalibilli branch.
---
1. Fresh clone of `kalibilli`; `cargo test` and `python3 sprint_count.py` pass there.
2. `tests/check.sh` green; GitHub CI green.
3. Walk `docs/DEMO.md` by hand and paste the real outputs into the README where quoted.
4. `git log --format='%ad %s' --date=iso`: every commit inside the event window.
5. README has lane, run commands, line count, limits and the AI-use section.
6. Report: commits, test results, line count, what the teammate checks before merge.
