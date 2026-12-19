---
name: modem-dsp
description: The pentatonic note modem in src/main.rs: synthesis, start-signal sync, Goertzel detection.
---
- Data notes: C-major pentatonic C5..C8 (16 notes); start signal C4 E4 G4 A4.
- 60 ms per note: 6 ms raised-cosine swell, 50 ms decay, 0.3 s ring, phase-continuous,
  level 0.3 x sqrt(523/f). Sound quality is a requirement: measure peak, RMS and centroid.
- Sync score = share of each start pitch among the four start pitches only (noise- and
  speaker-proof). Coarse 1/4-note steps, fine 1/64-note steps, threshold 0.5.
- Detection window 8..56 ms; 16 Goertzel powers minus 0.7 x the previous slot's (echo);
  confidence = 1 - second / best (feeds erasures and the clarity report).
- Tune only against `tests/air.rs` (living room exact, harsh rooms never wrong) and its sweep.
- Verify with the damage helpers in `tests/chimedrop.rs` (noise, clip, delay, echo, drift, dropouts).
