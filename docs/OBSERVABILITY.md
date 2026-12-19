# Observability

## Decode report (library, CLI `--json`, web UI "details" panel)
Every decode, successful or not, produces a `DecodeReport`:

| Field | Meaning |
|---|---|
| `outcome` | `ok` or the error kind (`no_signal`, `header_unrecoverable`, `payload_unrecoverable`, `checksum_mismatch`, `truncated`, …) |
| `sample_rate` | Hz of the input |
| `sync_offset_ms` | where the preamble was found |
| `sync_score` | 0..1 confidence of the preamble match |
| `snr_db` | estimated tone-to-rest energy ratio over data symbols |
| `symbols` | data symbols read |
| `symbols_corrected` | tones repaired by Reed-Solomon |
| `erasures_used` | low-confidence tones treated as erasures in the retry pass |
| `codewords` / `codewords_failed` | payload codeword counts |
| `message_len` | bytes (never the message itself) |
| `timings_us` | per stage: sync, demod, fec, total |

## CLI
- Results on stdout, diagnostics on stderr.
- `CHIMEDROP_LOG=debug` prints stage-by-stage lines on stderr.
- Exit codes: 0 ok, 1 decode failed cleanly, 2 bad usage, 3 I/O error, 4 input over a limit.

## Server (`chimedrop serve`)
- One JSON log line per request on stderr: `ts`, `req_id`, `method`, `path`, `status`,
  `bytes`, `duration_us`.
- `GET /healthz` → `ok`.
- `GET /metrics` → Prometheus text: `chimedrop_http_requests_total{status}`,
  `chimedrop_http_rejected_total{reason}`, `chimedrop_http_inflight`.

## Bench (`chimedrop bench`)
Reports trials, ok, clean failures, **wrong answers**, and the success rate per damage level,
plus throughput (decodes per second). The README quotes these numbers from a fixed seed.
