# CLAUDE.md — Project Guide for ChimeDrop

This repository is an entry for **Code Olympics Winter Championship 2026** in the **Sprint** discipline.
Read this file completely before modifying code.

## Hard Sprint Rules (Non-Negotiable)

1. **<= 300 counted lines total** across all non-test source files (`chimedrop.py`).
   - Run `python sprint_count.py` after every change. Exit code must be `0`.
   - Any line **> 120 characters** counts as multiple lines (`ceil(len / 120)`). Keep every line `<= 120` chars.
   - Blank lines, `#` comments, and **Python docstrings** are FREE (not counted).
   - Files in `tests/` (or matching `test_*.py`) are FREE, **must never contain runtime/app logic**—only tests.
   - **Never minify or pack statements onto one line** (`;` chaining, compressed one-liners) to game the counter; judges explicitly penalize this. Write clean, readable Python.
2. **Python 3 Standard Library Only** in `chimedrop.py`.
   - Allowed: `argparse`, `math`, `random`, `struct`, `sys`, `wave`, `zlib`, etc.
   - Forbidden in `chimedrop.py`: `numpy`, `scipy`, `sounddevice`, or any `pip` package.
3. **Commit History:** All code must be written during the Dec 18 18:00 UTC – Dec 21 18:00 UTC build window. Commit small, meaningful increments to feature branches or `main`.

## Architecture & CLI Contract

Keep `chimedrop.py` as a single self-contained CLI tool supporting these subcommands:

- `python chimedrop.py encode <text> <out.wav>`
  - Synthesizes a 16-bit mono PCM WAV chime carrying `<text>`.
  - Fails cleanly (non-zero exit, concise stderr message) on empty/oversized input or invalid path.
- `python chimedrop.py corrupt <in.wav> <out.wav> [--noise 0.15] [--clip 0.7] [--delay 0.25] [--seed 42]`
  - Injects realistic acoustic/channel damage: additive noise, soft/hard clipping distortion, and leading silence delay.
- `python chimedrop.py decode <in.wav>`
  - Finds the 2-note preamble, detects notes per slot with Goertzel, decodes Hamming(7,4), verifies CRC32.
  - On success: prints the exact decoded text and reports repaired bit errors (e.g., to stderr or clearly formatted output—keep stdout/CLI predictable and check `tests/test_chimedrop.py`).
  - On unrecoverable damage or bad WAV input: prints a clear failure message and exits non-zero. **Never return corrupted text.**

## Design Reference

See [docs/DESIGN.md](docs/DESIGN.md) for the exact DSP constants, pentatonic scale frequencies, symbol mapping, Hamming(7,4) layout, and frame format so both collaborators stay aligned.

## Verification Checklist (Run Before Every Commit)

```bash
python -m unittest discover -s tests -v
python sprint_count.py
```

Ensure both commands pass with exit code `0`, and check `git diff` for lines > 120 chars.
