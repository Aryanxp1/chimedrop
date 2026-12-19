# Guardrails

| Limit | Value | Error |
|---|---|---|
| Message | 120 bytes of UTF-8 (any Wi-Fi join string fits) | exit 2, one sentence |
| WAV file | 16 MB, 16-bit PCM, 1 or 2 channels | exit 3, sentence naming the file |
| Sample rate | 16 to 96 kHz | exit 3 when reading, refusal when decoding |
| `corrupt` values | finite and ≥ 0; clip clamped to 0.01..1; delay clamped to 30 s | exit 2 |
| Decoded bytes | must be UTF-8 to print as text | exit 1, refusal |
| `listen` buffer | last 30 s of audio, read 1 s at a time | memory stays bounded on an endless stream |
| Broadcast | `encode` warns that anyone who hears the chime can decode it | stderr line |

Behaviour: decoding never guesses. Any doubt is a refusal with a sentence.
