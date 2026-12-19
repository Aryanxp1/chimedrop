# Testing strategy

One command runs everything: `cargo test --workspace`.
`scripts/check.sh` adds formatting, clippy and a bench smoke run.

## Layers
| Layer | What | Oracle |
|---|---|---|
| GF(16) | field axioms over all 16×16 pairs: associativity, inverses, distributivity | exhaustive |
| Reed-Solomon | every message round-trips; every pattern of ≤ t errors corrected (exhaustive for single and double errors on fixed messages, seeded random for t); errors+erasures with 2e+f ≤ n−k corrected; beyond capacity never returns the original silently changed (result is error or a valid codeword, never a panic) | re-encode and compare |
| CRC-32 | known vectors ("123456789" → 0xCBF43926) | published check value |
| Frame | bytes → symbols → bytes for lengths 0..=MAX; interleaver is a permutation and its own inverse pair; length-lie rejected | identity |
| WAV | write→read identity; seeded random-bytes inputs never panic; limit violations return typed errors | identity / no panic |
| Modem | clean PCM round-trip at 16k, 44.1k, 48k; offset 0..2 s; gain 0.05..1.0; clipping; white noise at SNR 20→0 dB; room echoes; clock drift ±0.2% | identity |
| End to end | `encode → channel damage → decode` with fixed seeds; result is exact or a clean error | **wrong answers must be 0** |
| CLI | exit codes and JSON shape | snapshot of keys |
| Server | 405 on POST, 404 on unknown, traversal attempt 404, CSP header present, 431 on huge header | status codes |

## Rules
- Every random test uses a fixed seed printed on failure, so failures reproduce.
- A bug fix lands with the test that would have caught it.
- No test sleeps; the server test binds to port 0.
