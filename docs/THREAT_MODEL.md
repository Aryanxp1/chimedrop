# Threat model

## Assets
1. Correctness: the receiver must never accept a wrong message.
2. Availability: a hostile file or request must not crash or hang the decoder or server.
3. User data: the message (often a password) should not leave the user's device.

## Trust boundaries
| Boundary | Untrusted input |
|---|---|
| WAV reader | Arbitrary bytes from a file or upload |
| Decoder | Arbitrary PCM: noise, adversarial tones, huge or tiny buffers |
| Text encoder | Arbitrary user text (length, Unicode) |
| HTTP server (`serve`) | Arbitrary bytes on a socket |
| WASM FFI | Pointers and lengths passed from JavaScript |
| Browser page | Decoded text displayed back to the user |

## Threats and controls
| # | Threat | Control | Test |
|---|---|---|---|
| T1 | Wrong message accepted (random damage) | RS decode must succeed for every codeword + CRC-32 match | bench: wrong answers = 0 over thousands of damaged trials |
| T2 | Wrong message accepted (crafted audio for a different message) | Indistinguishable from a real chime by design: ChimeDrop is not authentication. Documented in README and on the page | doc check |
| T3 | Huge WAV / huge PCM causes memory or CPU blow-up | Hard limits on file size, duration, sample rate, channels (GUARDRAILS) | wav limit tests |
| T4 | Malformed WAV header causes panic or out-of-bounds | Bounds-checked parser, typed errors, random-bytes test | wav fuzz-style test (seeded) |
| T5 | Length field lies (claims 255 bytes in a short signal) | Decoder checks the signal is long enough before reading payload; typed error | frame tests |
| T6 | HTTP slowloris / big requests | Read timeout, header size cap, only GET/HEAD, fixed file allow-list, bounded worker threads | server tests |
| T7 | Path traversal in `serve` | No filesystem access at runtime: files are embedded, looked up in a fixed table | server test |
| T8 | XSS via decoded text | Page writes decoded text with `textContent` only; strict CSP without `unsafe-inline` | review + CSP header test |
| T9 | WASM FFI misuse (bad pointer/len) | JS glue is the only caller; Rust side validates lengths against limits before use | `scripts/test-web.mjs` (Node) |
| T10 | Secret leaks through logs | Logs and reports never include the message text, only its length and outcome | report test |
| T11 | Supply-chain compromise | Zero third-party crates; no CDN on the page | `cargo tree` shows workspace only |

## Out of scope
Confidentiality against eavesdroppers (sound is broadcast). A future version could add an
optional passphrase; not in this build.
