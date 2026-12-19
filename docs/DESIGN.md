# ChimeDrop Technical Design Spec

This document captures the shared architecture so both collaborators can build modules cleanly in parallel without breaking compatibility or blowing the 300-line Sprint budget.

---

## 1. Audio Parameters

| Parameter | Value | Rationale |
|---|---|---|
| Sample rate | `16000` Hz | High enough for harmonics up to 8 kHz, fast Goertzel, small WAV files |
| Format | 16-bit signed PCM, mono | Universal `wave` stdlib support |
| Symbol duration | `60` ms (`960` samples) | ~16.6 symbols/sec; short enough for ~3s chimes, long enough for clean frequency resolution (~16.7 Hz bin spacing) |
| Chime envelope | Fast attack (`5` ms) + exponential decay | Sounds like a wind chime rather than harsh square/sine beeps |

---

## 2. Frequencies & Pentatonic Scale

5 data notes in a C-major pentatonic scale (well separated to avoid spectral leakage at 16 kHz / 60 ms):

| Symbol | Note | Frequency (Hz) |
|---|---|---|
| `0` | C5 | `523.25` (or integer-aligned `525` / `550` if desired) |
| `1` | D5 | `587.33` |
| `2` | E5 | `659.25` |
| `3` | G5 | `783.99` |
| `4` | A5 | `880.00` |

**2-Note Preamble (Start Signal):**
Use two distinct marker frequencies outside or clearly ordered at the head of the frame—e.g. **C6 (`1046.50 Hz`) → G5 (`783.99 Hz`)** or a fixed 2-slot signature (`1046.50 Hz`, `1318.51 Hz` = C6, E6) so the decoder can distinguish the preamble from any payload note without false triggers.

*Tip for delay sync:* Slide a half-symbol (or small step, e.g. 4–8 ms) window across the start of the audio looking for peak preamble energy ratio `(E(P0) in slot t) + (E(P1) in slot t + sym_len)`, then refine sample offset around the peak before reading data slots.

---

## 3. Framing, CRC32 & Hamming(7,4)

### Payload Frame (Bytes before FEC)
```text
[ 1 byte: payload_len (1..64) ] [ N bytes: UTF-8 payload ] [ 4 bytes: CRC32 (big-endian) ]
```
Total uncoded bytes = `1 + N + 4` (for a 24-char Wi-Fi string, `29` bytes = `58` nibbles).

### Error Correction: Hamming(7,4)
Each byte splits into two 4-bit nibbles `(high, low)`. Each 4-bit nibble `(d1, d2, d3, d4)` encodes into a 7-bit codeword `(p1, p2, d1, p3, d2, d3, d4)` with standard even-parity syndrome bits:
- `p1 = d1 ^ d2 ^ d4`
- `p2 = d1 ^ d3 ^ d4`
- `p3 = d2 ^ d3 ^ d4`

Decoding computes 3-bit syndrome `(s1, s2, s3)`. If `syndrome != 0`, flip bit `syndrome - 1` and increment `repaired_errors`.

### Mapping 7-bit Codewords -> 5-Note Symbols
Because $5^2 = 25 < 128$ and $5^3 = 125 < 128$, **3 base-5 symbols give 125 states** (not quite 128), while **2 base-5 symbols give 25 states** ($\ge 16$ for a 4-bit nibble) and **4 base-5 symbols give 625 states** ($\ge 128$ or $\ge 256$).

Two clean options (pick one and keep `encode`/`decode` consistent):
- **Option A (Base-5 over 7-bit codeword, 3+1 or bit-packed pairs):** Pack 2 nibbles? Better: pack every **2 Hamming(7,4) codewords = 14 bits**? Wait: $5^6 = 15,625 < 16,384 = 2^{14}$. Instead, **1 codeword (7 bits, 0..127)** fits in **3 symbols if using 6 notes** ($6^3=216$), OR with **5 notes**:
  - **Option B (Cleanest for 5 notes, ~3.4s for 24 chars):** Encode each **4-bit nibble (0..15)** as **2 pentatonic symbols** (`sym_hi = val // 5` in `0..3`, `sym_lo = val % 5` in `0..4`), and encode **Hamming(7,4) at the bit stream level**: pack the 7-bit Hamming codewords into a continuous bitstream, split into **3-bit chunks**? Wait: `0..4` has 5 notes, so **2 bits per symbol** uses 4 notes (0..3) and reserves note `4` as an **alternating repeat/clock marker** (if two consecutive 2-bit symbols are identical, insert/map or use `4` to avoid sustained flat tones—which ALSO makes it sound way more like a wind chime!).
  - **Option C (Full 5-note base-5 stream):** Convert the entire Hamming-encoded byte/bit array (as one big Python `int`!) into **base-5 digits** (`divmod(n, 5)`). Python arbitrary-precision `int` makes arbitrary-length base-256 ↔ base-5 conversion **~4 lines of code**, uses all 5 pentatonic notes uniformly, and gives exact length recovery! (Note: a single corrupted symbol in big-int base-5 ripples across digits, so **per-codeword base-5** is much safer for FEC! e.g. **1 byte / 2 nibbles** or **3 bits (0..7) -> 2 base-5 symbols**, OR **4-bit nibble (0..15) -> 2 base-5 symbols** if Hamming(7,4) is applied across bit-packed nibbles, OR **7-bit codeword (0..127) -> 4 base-5 symbols? No, 7 bits fits in 4 symbols of base-5 (625) or 2 bits/note using 4 notes + 5th note as repeat-breaker**).

**Recommended: 4 data notes + 5th note as repeat-separator (or 2-bit/symbol with 5th note = "same as previous")**!
Wait—look how clean **"5th note = repeat previous 2-bit symbol"** is:
- Symbols `0, 1, 2, 3` encode 2-bit pairs (`00, 01, 10, 11`), except whenever the next 2-bit pair equals the previous 2-bit pair, emit note `4` (`A5`) instead!
- Result:
  1. Every slot strictly changes pitch (never two identical chimes in a row -> sounds genuinely musical AND immune to single-tone sustain/echo blur!).
  2. Each Hamming(7,4) codeword is 7 bits (pad stream to even bits) -> ~3.5 symbols per 4 payload bits -> 29 bytes = 406 bits = **203 symbols** × 25 ms? Wait: at `30 ms`/note = `6.1 s`; at `20 ms`/note = `4.0 s`; OR if **base-5 per 7-bit codeword? Wait:** 7 bits = 128 states; $5^3 = 125$ is only 3 short! What if we use **Hamming(7,4) -> 7 bits + 1 overall parity bit (SECDED Hamming(8,4))**? No, 2 symbols of 5 notes = 25 states (`0..24`), which fits 4 bits (`0..15`), so 25% wasted; vs 2-bit differential on 4+1 notes = 2 bits/symbol (`100%` of 2 bits/symbol, 0 wasted, ~3.5s at 18–20ms/note).
  - Lock down the exact mapping in `chimedrop.py` before splitting work so `encode` and `decode` share one table.

---

## 4. Suggested 2-Person Split

- **Dev A (`encode` + `corrupt`):**
  - Wind-chime synthesis (fundamental + soft harmonic overtone, chime envelope)
  - Framing (`len + payload + CRC32`) & Hamming(7,4) encoder
  - `corrupt` subcommand (white noise, clipping distortion, leading delay)
- **Dev B (`decode` + `tests`):**
  - Preamble sliding-window Goertzel sync & slot alignment
  - Per-slot Goertzel energy detector & symbol demapper
  - Hamming(7,4) syndrome repair + error counter + CRC32 verification
  - Comprehensive hostile-input & round-trip test suite in `tests/test_chimedrop.py`
