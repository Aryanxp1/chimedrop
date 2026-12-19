# ChimeDrop

**Share a Wi-Fi password, a pairing code or a ticket number as a short wind chime.
Anyone who hears it gets the exact text back, or a clear "try again". Never a wrong answer.**

- **Event:** CodeOlympics Winter 2026
- **Lane:** Precision — the whole product is a correctness promise, and one command proves it.
- **Language:** Rust, standard library only (zero third-party crates), plus a static web page.

## 60-second demo

```bash
cargo test --workspace                       # every test, one command
cargo run --release -p chimedrop-cli -- demo # encode, damage, decode, in one go
```

Or step by step:

```bash
alias chimedrop='cargo run -q --release -p chimedrop-cli --'
chimedrop encode "WIFI:S:Office;P:S3cr3t;;" out.wav   # 5.3 s chime
chimedrop corrupt out.wav noisy.wav                  # 700 ms late, quiet, clipped, 6 dB SNR
chimedrop decode noisy.wav                           # -> WIFI:S:Office;P:S3cr3t;;
chimedrop decode noisy.wav --json                    # machine-readable report
chimedrop bench --trials 2400                        # the adversarial harness below
chimedrop serve                                      # web UI at http://127.0.0.1:8787
```

## The proof: `chimedrop bench`

Seed 7, 300 trials per level, random messages of 1 to 64 bytes, random sample rates
(16 / 22.05 / 44.1 / 48 kHz):

| Damage | Exact | Clean failure | **Wrong** |
|---|---:|---:|---:|
| none | 300 | 0 | **0** |
| light: late start, quiet, 15-25 dB SNR | 300 | 0 | **0** |
| medium: clipping, 5-12 dB SNR, a dropout | 300 | 0 | **0** |
| heavy: hard clipping, 0-5 dB SNR, two dropouts, loud hum | 261 | 39 | **0** |
| room: echoes, speaker/mic clock drift up to 0.2%, 10-20 dB SNR | 300 | 0 | **0** |
| hostile: -10 to -2 dB SNR, four long dropouts | 26 | 274 | **0** |
| impostor: a real start signal then random notes | 0 | 300 | **0** |
| noise only | 0 | 300 | **0** |

**0 wrong answers in 2,400 trials**, decoding about 900x faster than real time on a laptop.

## Why it never returns a wrong message

1. Each tone carries 4 bits, which is exactly one symbol of a Reed-Solomon code over GF(16),
   so one wrong note costs one symbol, never more.
2. The header is RS(15,5) (repairs 5 wrong notes); the payload is RS(15,9) blocks (repair 3
   wrong notes each, or 6 notes the demodulator marked as uncertain), interleaved so a burst
   of noise is spread across blocks.
3. A CRC-32 over header and payload must match before anything is returned.

To return a wrong message, every block would have to mis-repair into a valid but different
block **and** the CRC-32 would have to collide (about 1 in 4.3 billion for random damage).
Otherwise the decoder returns a typed error saying what failed, with a plain-language hint.

## Who it is for

| Person | What they do | Where |
|---|---|---|
| Priya, a café owner | fills in network name and password, presses **Play chime** | web UI, Send |
| Arjun, a guest | presses **Listen**, holds his phone near the speaker, taps **Copy password** | web UI, Receive |
| Dev, an integrator | calls the library or `chimedrop decode --json` | CLI, `chimedrop-core` |
| Meera, a judge | runs `cargo test` and `chimedrop bench` | this README |

Details: [docs/PERSONAS.md](docs/PERSONAS.md).

## Architecture

```
crates/chimedrop-core   the codec: gf16, rs, crc32, frame, modem, wav, channel (damage harness)
                        #![forbid(unsafe_code)], std only, every input bounded by limits.rs
crates/chimedrop-cli    `chimedrop`: encode, decode, corrupt, bench, demo, serve
crates/chimedrop-wasm   raw wasm exports for the browser (the only crate with `unsafe`)
web/                    static UI: HTML, CSS, JS, chimedrop.wasm; no frameworks, no CDN
```

Signal: 16 notes of the C-major pentatonic scale from C5 (523 Hz) to C8 (4186 Hz), 40 ms
each with a bell envelope; a start signal of C4 E4 G4 A4 lets the decoder lock on however
late the recording starts. Detection uses the Goertzel algorithm.

## Security, guardrails and observability

- **Private by design:** the web page encodes and decodes in the browser; `serve` only hands
  out static files compiled into the binary (no disk access, so no path traversal).
- **Hard limits** on message size (200 bytes), WAV size (16 MiB), audio length (60 s),
  sample rate (16-96 kHz), HTTP request head (8 KiB), sockets (5 s timeouts) and workers
  (8 threads, bounded queue, 503 when full). All in [docs/GUARDRAILS.md](docs/GUARDRAILS.md).
- **Strict CSP** without `unsafe-inline`, `nosniff`, no referrer, mic allowed for self only.
- **No secrets in logs:** reports and logs carry message length and outcome, never the text.
- **Observability:** every decode yields a report (start offset, match score, signal quality,
  notes repaired, blocks failed, timings); `serve` logs one JSON line per request and exposes
  `/healthz` and Prometheus `/metrics`. See [docs/OBSERVABILITY.md](docs/OBSERVABILITY.md).
- Threats and the test for each control: [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md).

Exit codes: `0` ok, `1` clean decode failure, `2` bad usage, `3` I/O error, `4` over a limit.

## Honest limits

- Short messages only (up to 200 bytes; a Wi-Fi string is about 5 seconds of chime).
- Proven on audio files and simulated damage, including room echoes and clock drift. It has
  not yet been measured with a real speaker and microphone across a room; start within a metre.
- A chime is not encryption: anyone who hears it can decode it. It also does not prove who
  sent it.
- The microphone needs a secure page: `localhost` via `chimedrop serve`, or HTTPS hosting.

## Rebuilding the browser module

```bash
rustup target add wasm32-unknown-unknown
scripts/build-web.sh        # rebuilds web/chimedrop.wasm from crates/chimedrop-wasm
scripts/check.sh            # fmt, clippy -D warnings, tests, bench smoke, dependency check
```

## How AI was used

This entry was built by an AI coding agent (Claude, by Anthropic) working autonomously from
the starter pack in this repository: [AGENTS.md](AGENTS.md), [CLAUDE.md](CLAUDE.md),
`.claude/` (roles, skills, the build loop) and `docs/` (plan, personas, threat model,
guardrails, testing strategy, definition of done). The team chose the idea, the lane and the
constraints, reviewed the starter pack, and reviews every change before it is merged. The
starter pack's own review and score are in [docs/STARTER_PACK_REVIEW.md](docs/STARTER_PACK_REVIEW.md).
All code was written during the event window; the commit history shows each step.

## Team

- **Aryan** (@Aryanxp1)
- **Swarit** (@swaritbkp)
