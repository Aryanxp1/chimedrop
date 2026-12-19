# 2-minute judge demo

```bash
cargo build --release
alias chimedrop=./target/release/chimedrop
chimedrop encode "WIFI:S:Office;P:S3cr3t;;" out.wav   # play out.wav: a 5.3 s chime
chimedrop corrupt out.wav noisy.wav                  # noise, clipping, 0.25 s late start
chimedrop decode noisy.wav                           # WIFI:S:Office;P:S3cr3t;;
chimedrop corrupt out.wav awful.wav --noise 0.5 --clip 0.2
chimedrop decode awful.wav; echo "exit $?"           # a refusal, nothing on stdout, exit 1
cargo test -- --nocapture harness                    # "harness: ... exact, ... refused, 0 wrong"
python3 sprint_count.py                              # 295 of 300
```
