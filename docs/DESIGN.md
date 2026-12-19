# ChimeDrop technical design (Rust, Sprint)

Replaces the earlier Python/Hamming(7,4) draft. All numbers below live in `src/main.rs`.

## Audio
- Encode at 44 100 Hz, 16-bit mono PCM. Decode any rate from 16 to 96 kHz, mono or stereo.
- One note per 40 ms: 2 ms attack, bell-like exponential decay (45 ms), 3 ms release,
  4 ms silence. 150 ms of silence before and after.

## Notes
- Data symbol `s` (0..15) plays MIDI note `72 + 12*(s/5) + [0,2,4,7,9][s%5]`:
  C5 D5 E5 G5 A5 C6 D6 E6 G6 A6 C7 D7 E7 G7 A7 C8 (523 Hz to 4186 Hz).
- Start signal: C4 E4 G4 A4 (262 to 440 Hz), always first.

## Sync and detection
- Score a candidate start by the share of energy each start note puts at its own pitch,
  using the whole ringing part of the note (so misalignment either way lowers the score).
- Coarse scan in 1/8-note steps, then a fine search in 1/64-note steps around the best.
  Below a score of 0.35 there is no chime.
- Each data note: Goertzel energy at all 16 pitches over 3..32 ms; the strongest wins;
  confidence = 1 - second / best.

## Frame
```
header  = RS(15,5) of [version 1, len_hi, len_lo, 0xC, 0x3]      (repairs 5 wrong notes)
payload = message || CRC-32(len || message), as 4-bit nibbles,
          split into RS(15,9) blocks (repair 3 wrong notes each),
          sent column by column (block 0 note 0, block 1 note 0, ...)
```
GF(16) uses x^4 + x + 1 with generator 2. Parity sits at indices 0..p, message at p..15,
generator roots alpha^1..alpha^p.

## Decoding rules
1. Find the start signal, read 15 header notes, repair, check version and marker.
2. Read the payload notes the header promises; repair each block. If errors-only repair
   fails, retry treating the 1, 2, ... least confident notes as erasures
   (2 x errors + erasures <= parity).
3. Rebuild the bytes and check CRC-32. Any failure returns a sentence, never text.

A wrong answer needs every block to mis-repair into a valid but different block **and** a
CRC-32 collision (about 1 in 4.3 billion for random damage).
