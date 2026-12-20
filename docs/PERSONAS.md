# Personas and UX rules (command line)

| Person | Job | Success test |
|---|---|---|
| Priya, café owner | turn the Wi-Fi details into a chime file to play on a speaker | one command, a WAV, and a line saying how long it plays |
| Arjun, guest | decode a recording he made, or listen live | the exact password on stdout, or a sentence telling him what to try |
| Dev, integrator | script it into a kiosk or setup flow | clean stdout, report on stderr, documented exit codes, no prompts |
| Meera, judge | check it works, is right, and is small | `cargo test` passes, the harness prints 0 wrong, `sprint_count.py` shows ≤ 300 |

## UX rules
- Every error is one plain sentence with a next step ("Play it closer to the microphone."),
  never a stack trace or a debug value.
- stdout carries only the decoded text; everything else goes to stderr, so
  `chimedrop decode x.wav | pbcopy` copies just the password.
- A refusal prints nothing on stdout and exits 1, so scripts can't mistake it for text.
- `encode` says how long the chime is; `decode` says how many notes it repaired.
- `chimedrop --help` shows the four commands with their defaults.
- The chime itself is part of the UX: soft, slow enough to sound like music, never shrill.
