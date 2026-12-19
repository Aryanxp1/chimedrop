---
name: reed-solomon
description: Procedure for implementing and verifying Reed-Solomon over GF(16) in chimedrop-core.
---
- Field: GF(2^4) with primitive polynomial x^4 + x + 1 (0x13), generator alpha = 2.
- Code: n = 15, k = 9 (payload) or 5 (header), narrow-sense, first consecutive root alpha^1.
- Systematic encoding: codeword = message || remainder of message·x^(n-k) mod g(x).
- Decode: syndromes → (erasure locator) → Berlekamp-Massey on Forney syndromes → Chien
  search → Forney magnitudes. Reject when: number of roots ≠ degree of locator, a root
  points outside the codeword, or the corrected word has non-zero syndromes.
- Verify: exhaustive single/double error tests, seeded random up to capacity,
  errors+erasures with 2e+f ≤ n−k, and beyond-capacity cases never panic.
