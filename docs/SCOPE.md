# Scope and line budget

Counted lines in `src/main.rs` by section (Dec 19, total 295 of 300):

| Section | Lines |
|---|---:|
| constants | 11 |
| GF(16) | 24 |
| Reed-Solomon (encode, errors+erasures decode, retry) | 54 |
| Frame (CRC-32, header, interleaving) | 22 |
| Modem (notes, synthesis, sync, detection) | 55 |
| encode / decode | 38 |
| WAV + corrupt | 42 |
| command line | 49 |

## Rules
- Any new line must be paid for: name what it buys (works, lane fit, quality, originality).
- Never save lines by minifying. Save them by deleting features.

## Cut list (in this order, if a fix needs room)
1. Stereo WAV support (mono only).
2. Erasure retry (errors-only repair; heavy-damage success drops, wrong answers stay 0).
3. WAVE_FORMAT_EXTENSIBLE header support.

## Stop and ask a human when
- A push to `kalibilli` is rejected.
- A change would need a crate or more than 300 lines.
- One bug takes two hours without progress: log it in `docs/DEVLOG.md` and cut.
