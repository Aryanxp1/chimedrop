---
name: reed-solomon
description: Reed-Solomon RS(15,k) over GF(16) in src/main.rs, and how to verify it.
---
- GF(2^4), x^4 + x + 1, generator 2; tables EXP/LOG are re-derived in the tests.
- Systematic: parity at 0..p, message at p..15; generator roots alpha^1..alpha^p.
- Decode: syndromes → Berlekamp-Massey started from the erasure locator → Chien search →
  Forney (e = omega(X^-1) / lambda'(X^-1)). Reject unless roots == locator degree,
  2·errors + erasures ≤ p, and the corrected word has zero syndromes.
- Verify: exhaustive single and double errors; random errors+erasures up to capacity;
  random words beyond capacity return None or a valid codeword, never a panic.
