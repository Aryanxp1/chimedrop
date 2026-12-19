# Demo and manual checks

Run `cargo run --release -p chimedrop-cli -- serve` and open http://127.0.0.1:8787.

## Priya (Send)
- [ ] Wi-Fi tab: type a network name and password; the byte count and chime length update.
- [ ] Leave the name empty and press Play: a plain sentence asks for it.
- [ ] Press **Play chime**: the tubes light up note by note; the button is disabled until it ends.
- [ ] **Download WAV** saves `chime.wav`.
- [ ] Text tab: 201 bytes shows the count in red and refuses with a sentence.

## Arjun (Receive)
- [ ] **Open a recording** with the downloaded `chime.wav`: Wi-Fi details appear with **Copy password**.
- [ ] Open a WAV of silence or music: a plain sentence, no result card.
- [ ] **Listen** on a second device (or the same laptop, speakers on): the level bar moves,
      the status says it hears a chime, the result appears.
- [ ] Deny the microphone: the page explains and offers the file option.
- [ ] "What the decoder saw" shows the report.

## Meera (judge)
- [ ] `cargo test --workspace` passes on a fresh clone.
- [ ] `cargo run --release -p chimedrop-cli -- bench --trials 2100` prints wrong answers: 0.
- [ ] `curl -sI http://127.0.0.1:8787/` shows the Content-Security-Policy header.
- [ ] `curl -s http://127.0.0.1:8787/metrics` shows request counters.

## Accessibility
- [ ] Every control is reachable with Tab; tabs switch with the arrow keys.
- [ ] Status messages are announced (aria-live).
- [ ] Dark mode and reduced motion are respected.
