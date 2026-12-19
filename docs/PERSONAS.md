# Personas and UX rules

## 1. Priya, the host (sender)
Runs a small café. Wants guests on Wi-Fi without reading out a password.
- **Job:** fill network name and password, press one button, a chime plays.
- **Success:** from opening the page to hearing the chime in under 20 seconds, no typing of
  the special `WIFI:` syntax.
- **UX rules:** a Wi-Fi form (name, password, security type) builds the string for her;
  a free-text tab exists for everything else. Show length used out of the limit as she types.
  Big Play button, a Download WAV button, and the duration of the chime before she plays it.

## 2. Arjun, the guest (receiver)
Non-technical, on a phone.
- **Job:** press Listen, hold the phone near the speaker, get the password, copy it.
- **Success:** he either sees the exact text with a Copy button, or a plain sentence saying
  what to try (move closer, quieter room, play again). He never sees a wrong password.
- **UX rules:** one primary action. Live level meter so he knows the mic hears something.
  Errors are sentences, not codes. Option to open a WAV file instead of the mic.

## 3. Dev, the integrator
Wants to put ChimeDrop in a kiosk or a device-setup flow.
- **Job:** call a library or a CLI, get machine-readable results.
- **Success:** `chimedrop decode --json` gives a stable JSON report; exit codes are
  documented; the library API is three functions (`encode_to_pcm`, `decode_pcm`, `DecodeReport`).
- **UX rules:** `--help` on every command, examples in the README, no surprises in stdout
  (data on stdout, diagnostics on stderr).

## 4. Meera, the judge / auditor
Has ten minutes.
- **Job:** confirm it works, confirm it is right, read the code.
- **Success:** one command runs every test; one command runs the adversarial bench and
  prints "wrong answers: 0"; the README explains the correctness bound in five lines.
- **UX rules:** README starts with the 60-second demo; numbers in the README come from
  a command she can run herself.

## Shared UX principles
- Accessible: keyboard reachable, visible focus, labels on every input, contrast ≥ 4.5:1,
  status changes announced through an `aria-live` region, respects reduced motion.
- Private by default: encoding and decoding happen in the browser; the server only serves
  static files. Say so on the page.
- Honest: the page says the chime is not encryption; anyone who hears it can decode it.
