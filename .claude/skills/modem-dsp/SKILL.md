---
name: modem-dsp
description: Procedure for the pentatonic MFSK modem (synthesis, sync, Goertzel demod) in chimedrop-core.
---
- Data tones: C-major pentatonic C5..C8 (16 notes), 1 tone = 1 GF(16) symbol.
- Preamble: C4 E4 G4 A4. Symbol 40 ms; bell envelope (2 ms attack, exp decay, 4 ms silent tail).
- Synthesis in f32, peak 0.8, converted to i16 only in the WAV writer.
- Sync: coarse scan in 1/8-symbol steps scoring preamble tone energy over window energy;
  refine ±1/8 symbol in 1/64-symbol steps; pick the max.
- Demod: Goertzel energy for all 16 tones over the central 75% of each symbol window;
  decision = argmax; confidence = best / second best. Low-confidence symbols become
  erasure candidates for the retry pass.
- Verify with the channel harness at several sample rates, offsets, gains and SNRs.
