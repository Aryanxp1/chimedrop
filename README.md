# ChimeDrop

**Share a Wi-Fi password or a short code as a wind chime. Whoever records it gets back the
exact text, or a clear "try again". Never a wrong answer.**

- **Event:** CodeOlympics Winter 2026
- **Lane:** Sprint — one complete tool, `src/main.rs`, **295 of 300** counted lines
  (`python3 sprint_count.py`), Rust standard library only, zero crates.

## 2-minute demo

```bash
cargo build --release
./target/release/chimedrop encode "WIFI:S:Office;P:S3cr3t;;" out.wav   # a 5.3 s chime
./target/release/chimedrop corrupt out.wav noisy.wav                  # noise, clipping, late start
./target/release/chimedrop decode noisy.wav
# WIFI:S:Office;P:S3cr3t;;
# ok: 24 bytes, 0 notes repaired, checksum verified

./target/release/chimedrop corrupt out.wav awful.wav --noise 0.5 --clip 0.2 --delay 1
./target/release/chimedrop decode awful.wav; echo "exit $?"
# refused: No chime was found. Play it closer to the microphone.
# exit 1

cargo test                        # every test, about 15 s
python3 sprint_count.py           # 295 of 300
```

## The proof: zero wrong answers

`cargo test` includes a harness (`harness_zero_wrong_answers`) that encodes 400 random
messages, damages each one at random (noise from -8 to +12 dB SNR, hard clipping, dropouts,
room echo, late start) and counts the outcomes:

> **263 exact, 137 refused, 0 wrong.**

Other tests cover every single and double wrong note, 6,000 random error-and-erasure
patterns, clock drift of ±0.2% between speaker and microphone, silence, pure noise,
random notes after a real start signal, a forged-but-valid block, cut-off recordings and
20,000 hostile WAV files. Tests live in `tests/` and are not counted.

## How it works

1. **Notes as data.** Each 4-bit piece of the message plays one of 16 notes of the C-major
   pentatonic scale (C5 to C8). Any sequence of pentatonic notes sounds pleasant, so the
   data sounds like a wind chime.
2. **A start signal.** Four low notes (C4 E4 G4 A4) let the decoder find the message however
   late the recording starts.
3. **Listening.** The Goertzel algorithm measures each of the 16 pitches in every 40 ms note.
4. **Repair.** Reed-Solomon codes over GF(16), where one note is exactly one code symbol:
   a 15-note header repairs 5 wrong notes, each 15-note payload block repairs 3, or up to 6
   notes the decoder marked as uncertain. Blocks are interleaved, so a burst of noise is
   spread across them.
5. **Final check.** A CRC-32 over length and message must match. Returning a wrong message
   would need every block to mis-repair **and** a 1-in-4.3-billion checksum collision.
   Anything less certain is refused with a sentence saying what to try.

Full design: [docs/DESIGN.md](docs/DESIGN.md).

## Command line

```
chimedrop encode <TEXT> <OUT.wav>
chimedrop corrupt <IN.wav> <OUT.wav> [--noise 0.15] [--clip 0.7] [--delay 0.25] [--seed 42]
chimedrop decode <IN.wav>
```
- Decoded text goes to stdout and the report to stderr, so `chimedrop decode x.wav | pbcopy`
  copies just the password.
- Exit codes: `0` ok, `1` refused (nothing on stdout), `2` usage, `3` file problem.
- Limits: messages up to 200 bytes; WAV files up to 16 MB, 16-bit PCM, mono or stereo,
  16 to 96 kHz.

## Honest limits

- Short text only. A 24-byte Wi-Fi string is a 5.3 s chime; 200 bytes is about 28 s.
- Proven on WAV files and simulated damage (noise, clipping, echo, clock drift, dropouts).
  Speaker-to-microphone across a real room has not been measured yet.
- A chime is not encryption, and it does not prove who sent it: anyone who hears it can
  decode it.

## How AI was used

ChimeDrop was built by an AI coding agent (Claude, by Anthropic) working autonomously from
the starter pack in this repo: [AGENTS.md](AGENTS.md), [CLAUDE.md](CLAUDE.md), `.claude/`
(roles, skills, the build loop) and `docs/` (plan, design, line budget, threat model,
testing, definition of done). The team chose the idea, the lane and the constraints, set the
command-line contract, and reviews every change before it is merged. The starter pack's
review and scores are in [docs/STARTER_PACK_REVIEW.md](docs/STARTER_PACK_REVIEW.md). All
code was written during the event window; the commit history shows each step.

## Team

- **Aryan** (@Aryanxp1)
- **Swarit** (@swaritbkp)
