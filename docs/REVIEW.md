# Principal-engineer review of ChimeDrop (Sprint entry)

Two reviews of the same branch, Dec 19, 2026: before and after the upgrade.

## Before: 6/10 (commit 4a283c6)

| Area | Finding | Severity |
|---|---|---|
| Product fit | Never tested over the air, which is the whole point. A simulated phone speaker in a cafe decoded **0 of 40**; the start signal (C4-A4) sat where small speakers have no bass, and sync used whole-band energy, so broadband noise drowned it. | Blocker |
| Sound | 25 notes a second, peaks at -2 dBFS, hard note edges: it sounded like a modem, not a chime. The owner called it "not good". | Blocker |
| Real input | Only WAV files. No way to decode a live microphone stream. | High |
| Observability | One line: bytes and notes repaired. Nothing on where the chime started, how clean it was, or whether erasures were used. | Medium |
| Use-case fit | 200-byte limit (a 28 s chime) with no reason; the real use, a Wi-Fi join string, is at most about 110 bytes. | Medium |
| Echo | No handling of the previous note's ring or room reverb; a tiled kitchen decoded 25/40. | Medium |
| Security | Good: bounded WAV parser, no crates, no message in logs. Missing: a warning that sound is broadcast. | Low |
| Tests | Strong unit tests and a never-wrong harness; no acoustic model. | Medium |

## After: 9/10 now, 10/10 once one real two-device test passes

| Area | Change | Evidence |
|---|---|---|
| Over the air | Start signal is scored only against its own four pitches, so noise and a weak speaker cancel out. The previous note's ring is discounted (70%) before each decision. | Simulated phone speaker + room + clock drift + noise (`tests/air.rs`): cafe **0 → 39/40**, tiled kitchen **25 → 40/40**, big room **0 → 33/40**; **0 wrong** in every case. |
| Sound | 60 ms notes (17 a second), 6 ms raised-cosine swell, 50 ms bell decay that rings into the next note, phase-continuous so repeats ring on, quieter high notes, a closing C5 so the phrase resolves. | Peak 0.76 → 0.37, loudness -9 → -21 dBFS, spectral centre 1685 → 1277 Hz (`my name is aryan`). |
| Live input | `chimedrop listen <rate>` decodes raw PCM from any recorder (arecord, sox, ffmpeg) in one-second steps with a bounded 30 s buffer. `encode … -` streams the WAV to a player. | `encode_to_stdout_and_live_listen_from_a_raw_pcm_stream` |
| Codecs | Survives being sent as a voice note. | Decodes exactly after AAC 64k, Opus 24k and MP3 64k (manual ffmpeg run, Dec 19). |
| Observability | Report line: start time, clarity in dB, notes repaired, how many by erasure. Never the message. | CLI tests check the report and that it does not contain the text. |
| Use-case fit | 120-byte cap: fits any Wi-Fi join string (32-byte name, 63-byte password, syntax). | `every_length_round_trips_at_every_common_rate` |
| Robustness | Random damage harness at -16 to +8 dB SNR with clipping, dropouts, echo and late starts. | 286 exact, 14 refused, **0 wrong** of 300. |
| Code | Encoding is now decoding with the parity erased (the decoder fills it in), which removed the generator-polynomial code and its 7 lines. | Exhaustive RS tests unchanged and green. |
| Security | `encode` says "Anyone who hears it can decode it." Stream buffer bounded; WAV parser unchanged and fuzzed. | `wav_round_trips_and_hostile_bytes_never_panic` |

**Why not 10 yet:** every number above is simulated. One real test with two devices (laptop
speaker to a phone recorder, then a phone speaker to a laptop with `listen`) closes the last
gap. Steps are in `docs/DEMO.md`; it takes five minutes.

**Residual risks:** a 42-byte Wi-Fi string is an 11.7 s chime (the price of a calm tempo);
very reverberant, noisy, distant rooms (RT60 1 s, 3 dB SNR, beyond the critical distance)
mostly refuse (11/40) but never return a wrong answer; 2 lines of headroom under 300.
