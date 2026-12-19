# Guardrails — every limit in one place

All limits live in `crates/chimedrop-core/src/limits.rs` and are referenced from here.

| Limit | Value | Applies to | Error |
|---|---|---|---|
| `MAX_MESSAGE_BYTES` | 200 | encoder input (UTF-8 bytes) | `EncodeError::TooLong` |
| `MIN_SAMPLE_RATE` | 16 000 Hz | encoder and decoder | `*Error::SampleRate` |
| `MAX_SAMPLE_RATE` | 96 000 Hz | encoder and decoder | `*Error::SampleRate` |
| `MAX_WAV_BYTES` | 16 MiB | WAV reader | `WavError::TooLarge` |
| `MAX_DECODE_SECONDS` | 60 s of audio | decoder | `DecodeError::TooLong` |
| `MAX_CHANNELS` | 2 (stereo is mixed down) | WAV reader | `WavError::Unsupported` |
| HTTP header bytes | 8 KiB | `serve` | 431 |
| HTTP read timeout | 5 s | `serve` | connection closed |
| HTTP workers | 8 threads, bounded queue of 64 | `serve` | 503 when full |
| HTTP methods | GET, HEAD | `serve` | 405 |

## Behaviour rules
- Decoding never guesses. Any doubt ends in a typed error, never a "best effort" string.
- Text output is validated UTF-8. Non-UTF-8 payloads are reported as an error in text mode
  and as hex in `--json` mode.
- Messages are never written to logs, metrics or reports (only length and outcome).
- The decoder's work is bounded: sync search is O(samples × preamble), demod is O(symbols × tones).
