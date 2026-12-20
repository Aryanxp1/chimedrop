# Demo and the two-device test

## 2-minute judge demo
```bash
cargo build --release && alias chimedrop=./target/release/chimedrop
chimedrop encode "WIFI:S:Office;P:S3cr3t;;" out.wav    # play out.wav
chimedrop corrupt out.wav noisy.wav --noise 0.5        # noise ~5x louder than the chime
chimedrop decode noisy.wav                             # exact text + report line
chimedrop corrupt out.wav awful.wav --noise 2 --clip 0.2
chimedrop decode awful.wav; echo "exit $?"             # refusal, nothing on stdout, exit 1
cargo test -- --nocapture harness                      # "harness: ... exact, ... refused, 0 wrong"
python3 sprint_count.py                                # 299 of 300
```

## Two-device test (5 minutes; closes the last gap in docs/REVIEW.md)
1. On the laptop: `chimedrop encode "WIFI:T:WPA;S:Test;P:hello-123;;" wifi.wav`.
2. On a phone, open a voice recorder, press record, play `wifi.wav` from the laptop at normal
   volume about half a metre away, let it finish, stop recording.
3. Send the recording to the laptop (WhatsApp, mail), convert, decode:
   `ffmpeg -i rec.m4a -ac 1 -ar 48000 rec.wav && chimedrop decode rec.wav`.
4. Live, laptop listening: `arecord -q -f S16_LE -r 48000 -c 1 | chimedrop listen 48000`
   (macOS: `sox -q -d -t raw -r 48000 -e signed -b 16 -c 1 - | chimedrop listen 48000`),
   then play the WAV from the phone.
5. Note distance, room and result in `docs/DEVLOG.md`.
Make sure the recording covers the whole chime, from before it starts to after it ends.
