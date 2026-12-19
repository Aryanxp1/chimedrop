# Definition of Done

## Every change
- [ ] `tests/check.sh` passes (fmt, clippy -D warnings, tests, ≤ 300 counted lines, no crates, no line over 120).
- [ ] New behaviour has a test; a fixed bug has a regression test.
- [ ] No panics on input; errors are sentences with an exit code.
- [ ] No minified or chained code to save lines.
- [ ] Small commit, pushed to `kalibilli` only.

## Submission
- [ ] README: pitch, lane, 60-second demo, `cargo test`, line count, design, limits, AI use, team.
- [ ] Fresh clone: `cargo test` and `python3 sprint_count.py` both pass.
- [ ] Every commit inside the event window.
- [ ] Repo public, submission form sent (team).
