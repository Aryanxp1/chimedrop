---
name: line-budget
description: How to stay within Sprint's 300 counted lines without minifying.
---
- Measure with `python3 sprint_count.py` after `cargo fmt` (rustfmt.toml: width 120).
- Comments, doc comments and blank lines are free: explain generously.
- Lines over 120 characters count twice: keep under 120.
- Legitimate savings: delete a feature from the cut list in `docs/SCOPE.md`; replace a
  hand-rolled loop with an iterator that reads at least as clearly; hard-code a small,
  test-verified table instead of building it at run time.
- Not allowed: `;`-chained statements, single-letter names to shorten lines, cramming
  several expressions into one to dodge rustfmt, moving app logic into tests.
