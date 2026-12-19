# ChimeDrop technical design (Rust, Sprint)

All numbers below live in `src/main.rs`.

## Sound
- Encode at 44 100 Hz, 16-bit mono PCM. Decode any rate from 16 to 96 kHz, mono or stereo.
- One note every 60 ms. Each note: 6 ms raised-cosine swell, 50 ms exponential decay,
  rings for 0.3 s (fading over the last 0.1 s), so it overlaps the next notes like a chime.
- Phase runs on across notes, so a repeated note rings on instead of cancelling itself.
- Level 0.3 × sqrt(523 Hz / f): higher notes are quieter. Peaks stay under 0.4 (about -21 dBFS RMS).
- 150 ms of silence before; a closing C5 after the data so the phrase resolves.

## Notes
- Data symbol `s` (0..15) plays MIDI note `72 + 12*(s/5) + [0,2,4,7,9][s%5]`:
  C5 D5 E5 G5 A5 C6 D6 E6 G6 A6 C7 D7 E7 G7 A7 C8 (523 Hz to 4186 Hz).
- Start signal: C4 E4 G4 A4 (262 to 440 Hz).

## Sync
- A candidate start is scored by how much of the four start pitches' combined power sits at
  the right pitch in each of the four slots. Comparing the start pitches only with each other
  cancels broadband noise and a small speaker's weak bass (the earlier whole-band score failed
  completely with a simulated phone speaker in a cafe).
- Coarse scan in 1/4-note steps, fine search in 1/64-note steps; a score under 0.5 is no chime.

## Detection
- Window 8 ms to 56 ms of each slot; Goertzel power at all 16 pitches.
- Echo discount: subtract 70% of what each pitch had in the previous slot (the previous note
  and the room are still ringing), then pick the strongest.
- Confidence = 1 - runner-up / winner; it ranks notes for the erasure retry and gives the
  report's "clarity" (mean of -10·log10(1 - confidence)).

## Frame and repair
```
header  = RS(15,5) of [version 1, len_hi, len_lo, 0xC, 0x3]      (repairs 5 wrong notes)
payload = message || CRC-32(len || message), as 4-bit nibbles,
          in RS(15,9) blocks (repair 3 wrong notes each), sent column by column
```
- GF(16) with x^4 + x + 1 and generator 2; parity at 0..p, message at p..15, roots alpha^1..alpha^p.
- Decoder: Berlekamp-Massey started from the erasure locator, Chien search, Forney.
- Encoder: write the message, mark the p parity positions as erasures, and let the decoder
  fill them in (p erasures is exactly the code's capacity).
- Retry: errors only first, then the 1, 2, ... least confident notes as erasures.
- Accept only if every block decodes and the CRC-32 matches.

## Live listening
`listen <rate>` reads raw 16-bit mono PCM from stdin one second at a time, keeps the last 30
seconds, and runs the full decoder after every second. The first exact decode wins; end of
input without one is a refusal.
