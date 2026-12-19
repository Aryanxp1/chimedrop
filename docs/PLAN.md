# ChimeDrop — plan (Sprint lane)

## What it is
A command-line tool. `encode` turns up to 200 bytes of text into a pleasant pentatonic
chime (a Wi-Fi string is about 5 seconds). `decode` turns a recording back into exactly
that text, even after noise, clipping, echoes and a late start, or refuses with a sentence
saying what to try. `corrupt` damages a chime on purpose so anyone can check the claim.

## Why Sprint, and why Rust fits it
Sprint rewards one complete tool in 300 lines with the standard library only. Rust's
standard library has everything needed (files, maths, bytes), the compiler rules out a
whole class of crashes, and the result is a single fast binary. The correctness story is
the differentiator: a free test harness (outside the count) damages hundreds of chimes and
counts exact answers, refusals and **wrong answers (must be 0)**.

## Design in one screen (details in docs/DESIGN.md)
| Part | Choice | Why |
|---|---|---|
| Notes | 16 notes of C-major pentatonic, C5 to C8 | any order sounds musical; 16 notes = 4 bits |
| Start signal | C4 E4 G4 A4 below the data band | can't be confused with data; finds a late start |
| Detection | Goertzel per note on the steady part of each 40 ms note | cheap, exact frequencies |
| Repair | Reed-Solomon RS(15,k) over GF(16) | one wrong note = one symbol; 3 fixes per block, more with erasures |
| Burst guard | payload blocks interleaved column-wise | a noise burst is spread across blocks |
| Final check | CRC-32 over length + message | refuse rather than guess |

## Milestones
1. Starter pack for Sprint (this folder) — done.
2. GF(16) + RS with erasures + CRC-32, exhaustive tests — done.
3. Frame + modem + WAV + corrupt, round-trip and damage tests — done.
4. CLI contract, exit codes, never-wrong harness — done.
5. README demo, AI-use disclosure, final review against `docs/DEFINITION_OF_DONE.md`.
