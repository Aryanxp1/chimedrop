# Threat model

| # | Threat | Control (src/main.rs) | Test (tests/chimedrop.rs) |
|---|---|---|---|
| T1 | Wrong message accepted after damage | RS repair per block + CRC-32 must match | `harness_zero_wrong_answers`, `checksum_refuses_a_valid_but_wrong_block` |
| T2 | Random tones after a real start signal accepted | header version + marker, RS, CRC | `noise_silence_and_impostors_never_decode` |
| T3 | Malformed WAV crashes the reader | bounds-checked chunk walk, typed errors | `wav_round_trips_and_hostile_bytes_never_panic` |
| T4 | Huge file exhausts memory | 16 MB size check before reading | same test + CLI check |
| T5 | Length field lies | header checked against 200; cut-off audio refused | `cut_off_chime_is_reported_as_cut_off` |
| T6 | Bad flags or values crash `corrupt` | every flag validated: finite, ≥ 0, known name | `command_line_demo_and_exit_codes` |
| T7 | Supply chain | no crates at all | `tests/check.sh` (cargo tree) |
| T8 | Secret leaks | nothing is logged; the report line has length and repairs only | review |

Out of scope: secrecy (sound is broadcast; anyone who hears the chime can decode it) and
proving who sent a chime. Both are stated in the README.
