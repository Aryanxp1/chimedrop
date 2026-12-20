# Scope and line budget

Counted lines in `src/main.rs` by section (Dec 19 evening, total 298 of 300):

| Section | Lines |
|---|---:|
| constants | 11 |
| GF(16) | 16 |
| Reed-Solomon (decode with erasures, encode-by-erasure, retry) | 46 |
| Frame (CRC-32, header, interleaving) | 14 |
| Modem (notes, bell synthesis, sync, echo-aware detection) | 61 |
| encode / decode + report | 36 |
| WAV + corrupt | 43 |
| command line (encode, decode, listen, corrupt) | 71 |

## Rules
- Any new line must be paid for: name what it buys (works, lane fit, quality, originality).
- Never save lines by minifying. Save them by deleting features.

## Cut list (in this order, if a fix needs room)
1. The `--seed` option of `corrupt` (fixed seed).
2. Stereo WAV support (mono only; `listen` and phones' mono recordings still work).
3. Erasure retry (measured: costs 1 to 4 of 40 decodes in the hard room settings; wrong answers stay 0).

## Stop and ask a human when
- A push to `kalibilli` is rejected.
- A change would need a crate or more than 300 lines.
- One bug takes two hours without progress: log it in `docs/DEVLOG.md` and cut.
