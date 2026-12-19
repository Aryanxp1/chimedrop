# ChimeDrop

**Share a Wi-Fi password or a pairing code as a soft wind chime. Whoever hears it gets back
the exact text, or a clear "try again". Never a wrong answer.**

- **Event:** CodeOlympics Winter 2026, **Sprint** lane
- **One file:** `src/main.rs`, **298 of 300** counted lines (`python3 sprint_count.py`),
  Rust standard library only, zero crates.

## 2-minute demo

```bash
cargo build --release && alias chimedrop=./target/release/chimedrop
chimedrop encode "WIFI:S:Office;P:S3cr3t;;" out.wav     # an 8 s chime; play it
chimedrop corrupt out.wav noisy.wav --noise 0.5         # noise about 5x louder than the chime
chimedrop decode noisy.wav
# WIFI:S:Office;P:S3cr3t;;
# ok: 24 bytes | start 0.41 s | clarity 7 dB | 11 notes repaired (0 as erasures) | checksum ok
chimedrop corrupt out.wav awful.wav --noise 2 --clip 0.2
chimedrop decode awful.wav; echo "exit $?"
# refused: The start of the chime is too damaged to read. Try a quieter spot.   exit 1

# Over the air, live: play out.wav from one device, and on the other run
arecord -q -f S16_LE -r 48000 -c 1 | chimedrop listen 48000                  # Linux
sox -q -d -t raw -r 48000 -e signed -b 16 -c 1 - | chimedrop listen 48000    # macOS / Windows
chimedrop encode "my code 4471" - | aplay -q                                 # play straight to the speaker

cargo test                       # every test, about 40 s
python3 sprint_count.py          # 298 of 300
```

## Why it wins

1. **It cannot lie.** A message comes back only if every Reed-Solomon block repairs cleanly
   **and** a CRC-32 matches. Otherwise you get a sentence saying what to try. Returning a
   wrong message would need every block to mis-repair *and* a 1-in-4.3-billion collision.
2. **It sounds like a wind chime, not a modem.** Every note is from the C-major pentatonic
   scale, so any order is consonant. Notes swell in softly and ring into each other,
   higher notes play quieter, and a closing C resolves the phrase.
3. **One note is one code symbol.** 16 notes carry 4 bits each, exactly one symbol of a
   Reed-Solomon code over GF(16). A misheard note costs one symbol, never a burst of bits.
   Notes the listener was unsure of are retried as *erasures*, which doubles what can be repaired.
4. **Built for real rooms.** The start signal is detected against its own pitches only, so
   noise and a phone's weak bass cancel out; the previous note's ring is discounted before
   each decision. It also survives being sent as a voice note (AAC, Opus, MP3).
5. **Encoding is decoding.** The encoder writes the message, erases the parity symbols and
   lets the decoder fill them in: one algorithm, tested exhaustively, does both jobs.

## Proof (all in `cargo test`, none of it counted)

| Test | Result |
|---|---|
| 300 random messages, -16 to +8 dB SNR, clipping, dropouts, echo, late start | **286 exact, 14 refused, 0 wrong** |
| Simulated phone speaker in a living room, random clock drift and noise (`tests/air.rs`) | 8/8 exact |
| Harsh rooms: echoey, noisy, far, ±0.1% clock drift | 34/40 exact, **0 wrong** |
| Every single and double wrong note; 6,000 random error-and-erasure patterns | all repaired |
| Silence, pure noise, 200 random tunes after a real start signal, a forged-but-valid block | all refused |
| 20,000 hostile WAV files | no crash |
| Live `listen` from a raw PCM stream; `encode` to stdout | exact |

Room sweep, 40 Wi-Fi strings each (`cargo test --release --test air -- --ignored --nocapture`):

| Setting | Before upgrade | Now |
|---|---:|---:|
| Laptop, quiet office | 40/40 | 40/40 |
| Phone, living room | 40/40 | 40/40 |
| Phone, tiled kitchen | 25/40 | 40/40 |
| Phone, cafe noise | 0/40 | 39/40 |
| Phone, across a big room | 0/40 | 33/40 |
| Phone, noisy and far | 0/40 | 11/40 |

Wrong answers in every row: **0**. Details: [docs/REVIEW.md](docs/REVIEW.md).

## Use cases it is tuned for

| Use | Why sound | Fit |
|---|---|---|
| Joining Wi-Fi | guests hear the chime instead of typing a password | 120-byte cap fits any `WIFI:` string |
| Pairing a device | a speaker or kiosk "says" a code to a phone with no Bluetooth or network | short codes take 4 to 6 s |
| Offline handover | a ticket or order number between two devices with no connection | survives voice notes |
| Accessibility | a code you hear instead of read | exact, or a plain-language refusal |

## Command line

```
chimedrop encode <TEXT> <OUT.wav | ->     chimedrop decode <IN.wav>
chimedrop listen <RATE>                   (raw 16-bit mono PCM on stdin)
chimedrop corrupt <IN.wav> <OUT.wav> [--noise 0.15] [--clip 0.7] [--delay 0.25] [--seed 42]
```
- Text goes to stdout, the report to stderr: `chimedrop decode x.wav | pbcopy` copies only the password.
- Exit codes: `0` ok, `1` refused (nothing on stdout), `2` usage, `3` file problem.
- Limits: 120-byte messages; WAV up to 16 MB, 16-bit PCM, mono or stereo, 16 to 96 kHz;
  `listen` keeps only the last 30 s in memory.

## Security and privacy

- **Sound is broadcast.** Anyone in earshot can decode a chime, and a chime does not prove
  who sent it. `encode` says so every time. Use it for things that are fine to share in the
  room, like a guest Wi-Fi password, not for bank codes.
- Nothing is logged except what the decoder saw (start time, clarity, repairs); never the text.
- Hostile input is bounded: file size checked before reading, chunk walk bounds-checked,
  every option validated, no panics. No third-party code at all.

## Honest limits

- Every acoustic number above is from a simulation (speaker roll-off, room reverberation,
  clock drift, noise, recorder gain). It has not yet been measured with two real devices;
  `docs/DEMO.md` has the five-minute test.
- A calm tempo costs time: a 24-byte string is 8 s, a 42-byte Wi-Fi string 11.7 s.

## How AI was used

ChimeDrop was built by an AI coding agent (Claude, by Anthropic) working autonomously from
the starter pack in this repo: [AGENTS.md](AGENTS.md), [CLAUDE.md](CLAUDE.md), `.claude/`
(roles, skills, the build loop) and `docs/` (plan, design, line budget, threat model,
testing, definition of done, review). The team chose the idea, the lane and the
constraints, set the command-line contract, listened to the chimes and asked for a softer
sound, and reviews every change before it is merged. All code was written during the event
window; the commit history shows each step.

## Team

- **Aryan** (@Aryanxp1)
- **Swarit** (@swaritbkp)
