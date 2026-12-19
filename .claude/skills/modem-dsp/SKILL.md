---
name: modem-dsp
description: The pentatonic note modem in src/main.rs: synthesis, start-signal sync, Goertzel detection.
---
- Data notes: C-major pentatonic C5..C8 (16 notes); start signal C4 E4 G4 A4.
- 40 ms per note: 2 ms attack, exp decay tau 45 ms, 3 ms release, 4 ms silence; peak 0.8.
- Sync score = mean share of energy at each start note's pitch over its whole ringing part
  (36 ms). Coarse 1/8-note steps, fine 1/64-note steps, threshold 0.35.
- Detection window 3..32 ms of each note; decision = strongest of 16; confidence =
  1 - second / best (feeds the erasure retry).
- Verify with the damage helpers in `tests/chimedrop.rs` (noise, clip, delay, echo, drift, dropouts).
