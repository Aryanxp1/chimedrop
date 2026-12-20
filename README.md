<p align="center">
  <a href="https://youtu.be/CJ2LopcpE0s">
    <img src="docs/banner.svg" alt="ChimeDrop — 299 Lines of Rust, Text to Pentatonic Wind Chime, 0 Wrong Answers" width="100%" />
  </a>
</p>

<p align="center">
  <a href="https://youtu.be/CJ2LopcpE0s"><img src="https://img.shields.io/badge/Demo_Video-Watch_on_YouTube-FF0000?style=for-the-badge&logo=youtube&logoColor=white" alt="Demo Video" /></a>
  <a href="https://github.com/Aryanxp1/chimedrop/actions/workflows/ci.yml"><img src="https://github.com/Aryanxp1/chimedrop/actions/workflows/ci.yml/badge.svg" alt="CI Status" /></a>
  <a href="src/main.rs"><img src="https://img.shields.io/badge/Sprint_Line_Count-299%20%2F%20300-F59E0B?style=for-the-badge" alt="299 of 300 lines" /></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-stdlib_only_(0_crates)-DEA584?style=for-the-badge&logo=rust&logoColor=black" alt="Rust stdlib only" /></a>
  <a href="tests/chimedrop.rs"><img src="https://img.shields.io/badge/Wrong_Answers-0_of_300_trials-10B981?style=for-the-badge" alt="0 wrong answers" /></a>
  <a href="https://github.com/Aryanxp1/chimedrop/releases/tag/v1.0.1"><img src="https://img.shields.io/badge/Release-v1.0.1_(Win%20%7C%20Mac%20%7C%20Linux)-38BDF8?style=for-the-badge" alt="Release v1.0.1" /></a>
</p>

> **Watch the 3:40 Demo Video (hear the wind chime, noise recovery & CI proof):** https://youtu.be/CJ2LopcpE0s

**Share a Wi-Fi password or pairing code as a soft pentatonic wind chime. Whoever hears it gets back the exact text—or a clear refusal telling them what to try. Never a wrong answer.**

* **Event:** CodeOlympics Winter 2026 — **Sprint** lane
* **Implementation:** One Rust file ([src/main.rs](src/main.rs)), **299 of 300** counted lines (`python3 sprint_count.py`)
* **Dependencies:** **Zero** third-party crates — Rust standard library only

---

## Table of Contents

1. [Getting Started (Build & Install)](#getting-started-build--install)
2. [Quickstart (2-Minute Demo)](#quickstart-2-minute-demo)
3. [Command Reference](#command-reference)
4. [Over-the-Air & Live Microphone Usage](#over-the-air--live-microphone-usage)
5. [How It Works](#how-it-works)
6. [Proof & Test Suite](#proof--test-suite)
7. [Use Cases, Limits & Security](#use-cases-limits--security)
8. [Repository Layout & AI Disclosure](#repository-layout--ai-disclosure)

---

## Getting Started (Build & Install)

### Prerequisites
* **Rust toolchain** (1.85+; pinned to `1.97.0` in `rust-toolchain.toml` for consistent formatting/clippy)
* **Python 3** (only needed to run the official Sprint line counter `sprint_count.py`)

### Build from source (Linux / macOS / Windows)

```bash
git clone https://github.com/Aryanxp1/chimedrop.git
cd chimedrop
cargo build --release
```

This compiles the standalone binary at:
* Linux / macOS: `./target/release/chimedrop`
* Windows: `.\target\release\chimedrop.exe`

*(Prebuilt Linux, macOS, and Windows binaries are available on [GitHub Releases](https://github.com/Aryanxp1/chimedrop/releases) and built on every push by [GitHub Actions CI](.github/workflows/ci.yml).)*

### Sample Audio (Ready to Hear & Decode)
Two pre-generated chimes live in `samples/` so you can immediately listen or test decoding without running `encode` first:
* [samples/wifi_chime.wav](samples/wifi_chime.wav) — Clean 8.1 s chime encoding `"WIFI:S:Office;P:S3cr3t;;"`
* [samples/wifi_noisy.wav](samples/wifi_noisy.wav) — Same chime damaged with `--noise 0.5 --clip 0.7 --delay 0.25` (decodes back identically with 11 notes repaired)

---

## Quickstart (2-Minute Demo)

### Linux / macOS (Bash)

```bash
alias chimedrop=./target/release/chimedrop

# 1. Encode a message into an ~8 second wind chime
chimedrop encode "WIFI:S:Office;P:S3cr3t;;" out.wav

# 2. Simulate heavy noise (5x louder than the chime), clipping, and delay
chimedrop corrupt out.wav noisy.wav --noise 0.5

# 3. Decode the damaged recording (text on stdout, diagnostics on stderr)
chimedrop decode noisy.wav
# WIFI:S:Office;P:S3cr3t;;
# ok: 24 bytes | start 0.41 s | clarity 7 dB | 11 notes repaired (0 as erasures) | checksum ok

# 4. Overwhelm it to verify clean refusal (nothing on stdout, exit code 1)
chimedrop corrupt out.wav awful.wav --noise 2 --clip 0.2
chimedrop decode awful.wav; echo "exit $?"
# refused: The start of the chime is too damaged to read. Try a quieter spot.
# exit 1

# 5. Run all tests and verify the Sprint line budget
cargo test
python3 sprint_count.py
```

### Windows (PowerShell)

```powershell
# 1. Encode and play the chime
.\target\release\chimedrop.exe encode "WIFI:S:Office;P:S3cr3t;;" out.wav
start out.wav

# 2. Damage and decode
.\target\release\chimedrop.exe corrupt out.wav noisy.wav --noise 0.5
.\target\release\chimedrop.exe decode noisy.wav

# 3. Verify clean refusal on extreme damage
.\target\release\chimedrop.exe corrupt out.wav awful.wav --noise 2 --clip 0.2
.\target\release\chimedrop.exe decode awful.wav; echo "exit $LASTEXITCODE"
```

---

## Command Reference

```text
chimedrop encode <TEXT> <OUT.wav | ->
chimedrop decode <IN.wav>
chimedrop listen <RATE>
chimedrop corrupt <IN.wav> <OUT.wav> [--noise 0.15] [--clip 0.7] [--delay 0.25] [--seed 42]
```

### Subcommands

| Command | Arguments / Flags | Behavior |
|---|---|---|
| `encode` | `<TEXT>` `<OUT.wav \| ->` | Encodes up to **120 bytes** of UTF-8 text into a 44.1 kHz, 16-bit mono PCM WAV chime. Passing `-` writes the WAV bytes directly to `stdout` for piping to an audio player. |
| `decode` | `<IN.wav>` | Reads a 16-bit PCM WAV (mono or stereo, **16–96 kHz**, up to **16 MB**), locates the start signal, repairs damaged symbols, verifies CRC-32, prints decoded text to `stdout`, and prints stats to `stderr`. |
| `listen` | `<RATE>` | Continuously reads raw signed 16-bit little-endian mono PCM (`16000`–`96000` Hz) from `stdin` in 1-second chunks (keeping a bounded 30-second sliding buffer) until a chime decodes or the stream ends. |
| `corrupt` | `<IN.wav>` `<OUT.wav>` `[options]` | Channel simulator for testing. Defaults: `--noise 0.15` (Gaussian stddev), `--clip 0.7` (hard clip × peak), `--delay 0.25` (leading silence in seconds), `--seed 42` (PRNG seed). |

### Output Streams & Exit Codes

* **Clean piping:** Decoded text goes strictly to `stdout`; all status/diagnostics go to `stderr`. On refusal, **nothing** is printed to `stdout`.
  * macOS: `chimedrop decode x.wav | pbcopy`
  * Windows: `.\target\release\chimedrop.exe decode x.wav | clip`
  * Linux: `chimedrop decode x.wav | xclip -selection clipboard`
* **Exit codes:**
  * `0` — Success (exact message decoded and verified, or file written)
  * `1` — Refused (no chime found, cut off, too damaged, checksum failed, or non-UTF-8)
  * `2` — Usage / argument error (invalid command, unknown flag, message > 120 bytes)
  * `3` — File / I/O / WAV format error (missing file, > 16 MB, unsupported WAV format)

---

## Over-the-Air & Live Microphone Usage

Play `out.wav` from one device (phone/laptop) and listen live from another:

```bash
# Linux (ALSA microphone -> chimedrop)
arecord -q -f S16_LE -r 48000 -c 1 | ./target/release/chimedrop listen 48000

# macOS / Windows (SoX microphone -> chimedrop)
sox -q -d -t raw -r 48000 -e signed -b 16 -c 1 - | ./target/release/chimedrop listen 48000

# Stream directly from encoder to speaker (Linux)
./target/release/chimedrop encode "my code 4471" - | aplay -q
```

To decode a phone voice note (`m4a`, `ogg`, `mp3`):

```bash
ffmpeg -i recording.m4a -ac 1 -ar 48000 recording.wav
./target/release/chimedrop decode recording.wav
```

---

## How It Works

1. **Musical Pentatonic Alphabet:** Each 4-bit nibble maps to one of 16 notes on the C-major pentatonic scale (`C5`–`C8`), preceded by a 4-note start signal (`C4 E4 G4 A4`) below the data band and resolved by a closing `C5`. Notes swell over 6 ms, decay over 50 ms, keep continuous phase across repeats, and scale down high frequencies—sounding like a wind chime instead of a modem.
2. **Room-Proof Sync & Detection:** The start signal is scored strictly by comparing its 4 pitches against each other (cancelling broadband noise and small-speaker bass roll-off). Data slots use the Goertzel algorithm and discount 70% of the previous note's energy to handle room reverb and ringing.
3. **Reed-Solomon + Erasures + Interleaving:** Each note is one symbol in `GF(16)`. A `RS(15,5)` header repairs up to 5 wrong notes; interleaved `RS(15,9)` payload blocks repair up to 3 wrong notes each, or up to **6** low-confidence notes when retried as erasures. Encoding itself uses the erasure decoder (erasing parity positions and letting the decoder solve them).
4. **Never-Wrong Guarantee:** Every decoded frame must pass a `CRC-32` over length and payload. Returning a wrong message would require every Reed-Solomon block to mis-repair *and* a 1-in-4.3-billion CRC collision. Otherwise ChimeDrop refuses with a clear next step.

Full technical specification: [docs/DESIGN.md](docs/DESIGN.md) · Before/after review: [docs/REVIEW.md](docs/REVIEW.md)

---

## Proof & Test Suite

All tests live in `tests/` and are excluded from the 300-line Sprint count.

```bash
# Run the full unit, CLI, adversarial WAV, and never-wrong harness (~40 s)
cargo test

# Run the over-the-air room acoustic simulation sweep
cargo test --release --test air -- --ignored --nocapture

# Run the full CI gate (fmt, clippy -D warnings, tests, line count, std-only, width <= 120)
tests/check.sh

# Check the official Sprint line count (must be <= 300)
python3 sprint_count.py
```

| Verification | Result |
|---|---|
| 300 random messages (-16 to +8 dB SNR, clipping, dropouts, echo, late start) | **282 exact, 18 refused, 0 wrong** (`--release` harness) |
| Simulated phone speaker in living room with clock drift & noise (`tests/air.rs`) | **8/8 exact** |
| Harsh rooms (echoey, noisy, far, ±0.1% clock drift) | **34/40 exact, 0 wrong** |
| Single & double wrong notes; 6,000 random error+erasure patterns | **100% repaired** |
| Silence, pure noise, 200 random post-preamble tunes, forged valid RS block | **100% refused** |
| 20,000 hostile/malformed WAV byte payloads | **0 panics** |
| Live `listen` over raw PCM stream & `encode` to stdout | **Exact** |

---

## Use Cases, Limits & Security

* **Best fit:** Sharing guest Wi-Fi (`WIFI:` strings up to 120 bytes), short pairing/OTP codes, offline kiosk handovers, and accessible audio codes. Survives lossy voice-note compression (AAC, Opus, MP3).
* **Honest limits:** Acoustic numbers come from physical room/speaker simulations (`tests/air.rs`); two-device real-room testing is documented in [docs/DEMO.md](docs/DEMO.md). A 24-byte Wi-Fi string takes ~8 s; 42 bytes takes ~11.7 s.
* **Security & privacy:** Sound is broadcast—anyone in earshot can decode a chime, and `encode` warns of this on stderr. Nothing sensitive is logged in decode reports. All file reads (16 MB cap), WAV chunk walks, and CLI options are bounds-checked with zero external dependencies.

---

## Repository Layout & AI Disclosure

```text
chimedrop/
├── src/main.rs          # Entire ChimeDrop tool (299 / 300 counted lines, stdlib only)
├── samples/             # Ready-to-play sample clean & noisy chimes (not counted)
├── tests/
│   ├── chimedrop.rs     # Exhaustive GF(16)/RS/CRC, CLI, hostile WAV, never-wrong harness
│   ├── air.rs           # Over-the-air speaker, reverb room, clock-drift simulation
│   └── check.sh         # CI verification gate
├── docs/                # Design, plan, scope/line budget, demo, threat model, review
├── sprint_count.py      # Official Code Olympics Winter 2026 line counter
├── Cargo.toml           # Zero dependencies
└── README.md
```

### How AI Was Used (Rule R7)
ChimeDrop was built during the Dec 18–21, 2026 event window using AI coding assistants (**Claude** via Claude Code and **Gemini** via Antigravity) guided by the repository's specification pack ([AGENTS.md](AGENTS.md), [CLAUDE.md](CLAUDE.md), `.claude/`, and `docs/`). The team defined the idea, Sprint constraints, CLI contract, acoustic quality bar, and reviewed/merged all commits.

### Team
* **Aryan** ([@Aryanxp1](https://github.com/Aryanxp1))
* **Swarit** ([@swaritbkp](https://github.com/swaritbkp))
