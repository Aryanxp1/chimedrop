# ChimeDrop

**ChimeDrop** turns a short text message into a pleasant wind-chime `.wav` tune and decodes that tune back into the exact text—even with background noise, distortion, or playback delay. If the audio is too damaged, it fails cleanly rather than returning wrong text.

* **Competition:** Code Olympics Winter Championship 2026
* **Discipline:** `Sprint` (<= 300 counted lines, Python 3 standard library only)

---

## How It Works

1. **Frame & Verify:** Encodes the UTF-8 payload with a length header and a `zlib.crc32` checksum so corrupted messages are never accepted as valid.
2. **Error Correction:** Protects payload bytes with a **Hamming(7,4)** code (repairs 1 bit error in every 7-bit block and reports how many errors were fixed).
3. **Musical Modulation:** Maps coded bits onto a **5-note pentatonic scale** preceded by a fixed **2-note start signal** (preamble) for delay-tolerant synchronization. Smooth chime envelopes keep the output pleasant in any note order.
4. **Goertzel Decoding:** Scans the WAV audio to lock onto the preamble, measures per-slot note energy using the Goertzel algorithm, repairs single-bit errors, and verifies the CRC32 checksum.

---

## Quickstart (2-Minute Judge Demo)

Requires **Python 3** with **zero external packages**.

```bash
# 1. Encode a short message into a chime WAV file
python chimedrop.py encode "WIFI:S:Office;P:S3cr3t;;" out.wav

# 2. Add noise, distortion, and leading delay
python chimedrop.py corrupt out.wav noisy.wav

# 3. Decode the damaged audio and view repaired bit errors
python chimedrop.py decode noisy.wav

# 4. Run the test suite
python -m unittest discover -s tests -v

# 5. Verify Sprint line budget (<= 300 counted lines, <= 120 chars/line)
python sprint_count.py
```

---

## Project Structure

```text
chimedrop/
├── chimedrop.py           # Single-file Sprint CLI tool (stdlib only, <= 300 lines)
├── sprint_count.py        # Official Code Olympics Winter 2026 line counter
├── tests/
│   └── test_chimedrop.py  # Automated round-trip, corruption, and edge-case tests
├── docs/
│   └── DESIGN.md          # DSP, framing, Hamming(7,4), and collaboration spec
├── CLAUDE.md              # Coding rules & guidance for Claude Code / AI agents
└── README.md
```

---

## Key Engineering Decisions

* **Pentatonic scale over arbitrary FSK tones:** Any sequence of pentatonic notes remains consonant, turning data transmission into a soft wind-chime melody.
* **Goertzel algorithm over full FFT:** Only 5 target frequencies (+ preamble tones) need detection per time slot, making Goertzel compact, fast, and easy to write in pure Python stdlib.
* **Hamming(7,4) + CRC32:** Hamming repairs isolated symbol/bit errors caused by noise or clipping; CRC32 guarantees that unrecoverable damage produces an explicit failure instead of garbled output.
* **Single-file standard-library architecture:** Built strictly with `wave`, `math`, `struct`, `zlib`, `random`, and `argparse`/`sys` to satisfy Sprint's zero-dependency constraint.

---

## Honest Limits

* Designed for **short text payloads** (e.g., Wi-Fi credentials, OTPs, short codes), not files.
* Verified on `.wav` audio files; live speaker-to-microphone air-gap transmission across a room is acoustic-environment dependent and treated as a stretch goal.
* Not encrypted by itself—anyone who hears the chime can decode the payload unless encrypted beforehand.

---

## AI Tools Disclosure

Per Code Olympics Rule R7, AI coding assistants (including Claude Code) were used for scaffolding, documentation, DSP prototyping, and test generation. All code is reviewed, tested, and understood by the team.

---

## Team

* **Aryan** (`@Aryanxp1`)
* **Swarit** (`@swaritbkp`)
