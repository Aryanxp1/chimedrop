# ChimeDrop — build plan

## What we are building
ChimeDrop turns a short message (a Wi-Fi string, a pairing code, a ticket id) into a
pleasant pentatonic chime, and turns the chime back into **exactly** the same bytes, or
into a clean, explained failure. It must never return a wrong message.

## Lane: Precision
CodeOlympics Winter 2026 offers Sprint, Precision, Endurance and Freestyle.

| Lane | Fit | Why |
|---|---|---|
| Sprint (≤300 lines, stdlib only) | No | Rust + Reed-Solomon + a modem + a web UI cannot honestly fit 300 lines. |
| **Precision** | **Yes** | The whole product is a correctness promise: exact text or clean failure. Judges get one command (`cargo test --workspace`) that proves it. |
| Endurance | Possible | We have a UI and a server, but our story is "provably right", not "biggest". |
| Freestyle | Fallback | If the teammate prefers it. Nothing in the code depends on the lane. |

If the teammate has already chosen a lane in the repo, we follow it and only rewrite the
"Lane" section of the README.

## Architecture
```
crates/
  chimedrop-core/   std-only library, #![forbid(unsafe_code)]
    gf16.rs         GF(2^4) arithmetic (tables built at compile time)
    rs.rs           Reed-Solomon RS(15,k) encode + errors-and-erasures decode
    crc32.rs        CRC-32 (IEEE) for the final end-to-end check
    frame.rs        bytes <-> symbols: header, length, payload, CRC, interleaving
    modem.rs        symbols <-> PCM: pentatonic MFSK synth, preamble sync, Goertzel demod
    wav.rs          strict, bounded 16-bit PCM WAV reader/writer
    channel.rs      deterministic damage harness: noise, clipping, offset, gain, dropouts
    rng.rs          tiny seeded PRNG (tests, harness; never for secrets)
    report.rs       decode report (observability: what was found, fixed, rejected)
  chimedrop-cli/    `chimedrop` binary: encode, decode, corrupt, bench, serve
  chimedrop-wasm/   cdylib for the browser; the only crate allowed `unsafe` (FFI boundary)
web/                static UI (HTML/CSS/JS + chimedrop.wasm), no frameworks, no CDN
```

## Signal design
- 16 data tones = C-major pentatonic from C5 (523 Hz) to C8 (4186 Hz). Any sequence of
  pentatonic notes sounds consonant, so data sounds like a wind chime.
- 1 tone = 4 bits = 1 Reed-Solomon symbol over GF(16). A wrong tone costs exactly one RS symbol.
- Preamble: C4 E4 G4 A4, below the data band, used to find the start at any offset.
- Symbol length 40 ms with a bell envelope (fast attack, exponential decay, short tail gap).
- Header codeword RS(15,5) (corrects 5 wrong tones) carries version, profile and length.
- Payload codewords RS(15,9) (corrects 3 wrong tones each, or 6 erasures), interleaved
  column-wise so a burst of noise is spread across codewords.
- CRC-32 over header + payload. A message is returned only if every codeword decodes and
  the CRC matches. Otherwise the decoder returns a typed error explaining what failed.

## Correctness argument (what "never wrong" means)
Returning a wrong message requires (a) every RS codeword to decode to a valid but wrong
codeword and (b) a CRC-32 collision. For random damage, (b) alone happens with probability
about 2^-32 per frame. We state this bound honestly and test it with a large adversarial
harness (`chimedrop bench`) that counts wrong answers separately from clean failures.

## Milestones (each ends green on `scripts/check.sh`)
1. Starter pack + workspace skeleton + CI script.
2. GF(16), RS, CRC with exhaustive and property tests.
3. Frame + interleaver with round-trip tests.
4. Modem + WAV + sync, round trip through PCM with damage.
5. CLI: encode / decode / corrupt / bench with JSON output and exit codes.
6. WASM + web UI for the personas; `chimedrop serve` with security headers and metrics.
7. README (lane, one-command run, AI use), demo script, final review.
