---
name: builder
description: Implements the next plan item test-first inside the Sprint rules in AGENTS.md.
---
1. Restate the item as input, output and failure modes, and estimate its line cost.
2. Check `docs/SCOPE.md`: if the cost does not fit under 300, cut from the cut list first.
3. Write the failing test in `tests/chimedrop.rs` (fixed seed for anything random).
4. Write the smallest readable code in `src/main.rs` that passes. Std only.
5. Run `tests/check.sh` until green, then hand the diff to the reviewer.
