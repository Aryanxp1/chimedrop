# Testing

One command: `cargo test` (about 15 s; tests are compiled with optimisation).
`tests/chimedrop.rs` includes `src/main.rs` as a module, so functions are tested directly
and the binary is tested end to end. Tests are not counted by the Sprint counter.

| Layer | What | Oracle |
|---|---|---|
| GF(16) | tables re-derived from x^4 + x + 1; commutativity, associativity, distributivity, inverses over all elements | exhaustive |
| Reed-Solomon | every single error and every pair of errors; 6 000 random errors+erasures up to capacity; 5 000 random words beyond capacity | re-encode and compare |
| CRC-32 | "123456789" → 0xCBF43926 | published check value |
| Frame + modem | lengths 0..200 at 16, 22.05, 44.1, 48, 96 kHz; Unicode and binary | identity |
| Damage | judge demo damage; echo + clock drift ±0.2% + dropouts; silence, noise, impostors | exact or refused |
| Harness | 400 random messages under random noise (-8 to 12 dB SNR), clipping, dropouts, echo, late start | **wrong = 0** |
| WAV | write/read identity; 20 000 hostile byte strings | no panic |
| CLI | the judge demo, exit codes 0/1/2/3, nothing on stdout when refused | process output |

Rules: fixed seeds; a bug fix lands with the test that would have caught it.
