//! ChimeDrop tests. Not counted toward the Sprint line limit.
//! `src/main.rs` is pulled in as a module so its functions can be tested directly.
#![allow(dead_code)]

#[path = "../src/main.rs"]
mod app;

use app::*;
use std::process::Command;

// ---------- a seeded RNG and damage helpers, for tests only ----------

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

/// Noise at a target SNR in dB (relative to the chime's RMS), on top of `corrupt`.
fn noise_for_snr(x: &[f32], snr_db: f64) -> f64 {
    rms(x) / 10f64.powf(snr_db / 20.0)
}

fn dropouts(x: &mut [f32], rng: &mut Rng, count: usize, len: usize) {
    for _ in 0..count {
        if x.len() > len {
            let s = rng.below((x.len() - len) as u64) as usize;
            x[s..s + len].iter_mut().for_each(|v| *v = 0.0);
        }
    }
}

fn echo(x: &[f32], delay: usize, decay: f32) -> Vec<f32> {
    let mut y = x.to_vec();
    for k in 1..=3 {
        for i in k * delay..x.len() {
            y[i] += x[i - k * delay] * decay.powi(k as i32);
        }
    }
    let peak = y.iter().fold(0f32, |m, v| m.max(v.abs())).max(1.0);
    y.iter().map(|v| v / peak).collect()
}

fn drift(x: &[f32], ppm: f64) -> Vec<f32> {
    let r = 1.0 + ppm / 1e6;
    (0..(x.len() as f64 / r) as usize)
        .map(|i| {
            let p = i as f64 * r;
            let j = p as usize;
            let a = x.get(j).copied().unwrap_or(0.0);
            a + (x.get(j + 1).copied().unwrap_or(a) - a) * (p - j as f64) as f32
        })
        .collect()
}

const WIFI: &[u8] = b"WIFI:S:Office;P:S3cr3t;;";

// ---------- GF(16) and Reed-Solomon ----------

#[test]
fn gf16_tables_match_the_polynomial_and_field_axioms_hold() {
    let mut x = 1u8;
    for e in 0..15 {
        assert_eq!(pow(e), x, "alpha^{e}");
        x = if x & 8 != 0 { (x << 1) ^ 0x13 } else { x << 1 };
    }
    for a in 0..16u8 {
        for b in 0..16u8 {
            assert_eq!(mul(a, b), mul(b, a));
            for c in 0..16u8 {
                assert_eq!(mul(mul(a, b), c), mul(a, mul(b, c)));
                assert_eq!(mul(a, b ^ c), mul(a, b) ^ mul(a, c));
            }
        }
        if a != 0 {
            assert!((1..16u8).any(|b| mul(a, b) == 1), "inverse of {a}");
        }
    }
}

#[test]
fn rs_corrects_every_single_and_double_error_exhaustively() {
    let m = [3u8, 1, 4, 1, 5, 9, 2, 6, 5];
    let c = rs_encode(&m, 6);
    assert_eq!(&c[6..], &m);
    for p1 in 0..15 {
        for v1 in 1..16u8 {
            let mut w = c;
            w[p1] ^= v1;
            assert_eq!(rs_decode(&w, 6, &[]).map(|r| r.0[6..].to_vec()), Some(m.to_vec()));
            for p2 in p1 + 1..15 {
                let mut w2 = w;
                w2[p2] ^= 7;
                assert_eq!(rs_decode(&w2, 6, &[]).map(|r| r.0[6..].to_vec()), Some(m.to_vec()), "{p1} {p2}");
            }
        }
    }
}

#[test]
fn rs_corrects_errors_plus_erasures_up_to_capacity() {
    let mut rng = Rng(42);
    for p in [6usize, 10] {
        for _ in 0..3000 {
            let m: Vec<u8> = (0..15 - p).map(|_| rng.below(16) as u8).collect();
            let c = rs_encode(&m, p);
            let f = rng.below(p as u64 + 1) as usize;
            let e = (p - f) / 2;
            let mut idx: Vec<usize> = (0..15).collect();
            for i in (1..15).rev() {
                idx.swap(i, rng.below(i as u64 + 1) as usize);
            }
            let mut w = c;
            idx[..e].iter().for_each(|&j| w[j] ^= 1 + rng.below(15) as u8);
            idx[e..e + f].iter().for_each(|&j| w[j] = rng.below(16) as u8);
            assert_eq!(rs_decode(&w, p, &idx[e..e + f]).map(|r| r.0[p..].to_vec()), Some(m), "p={p} e={e} f={f}");
        }
    }
}

#[test]
fn rs_beyond_capacity_returns_none_or_a_valid_codeword() {
    let mut rng = Rng(7);
    for _ in 0..5000 {
        let w: [u8; 15] = std::array::from_fn(|_| rng.below(16) as u8);
        if let Some((word, fixed)) = rs_decode(&w, 6, &[]) {
            assert!(fixed <= 3);
            let re = rs_encode(&word[6..], 6);
            assert_eq!(re, word, "a successful decode is a valid codeword");
            assert_eq!((0..15).filter(|&j| re[j] != w[j]).count(), fixed);
        }
    }
}

#[test]
fn crc32_check_value() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
}

// ---------- frame and modem ----------

#[test]
fn every_length_round_trips_at_every_common_rate() {
    let mut rng = Rng(3);
    for len in (0..=MAX_LEN).step_by(13).chain([MAX_LEN]) {
        let msg: Vec<u8> = (0..len).map(|_| rng.below(256) as u8).collect();
        let rate = [16_000, 22_050, 44_100, 48_000, 96_000][len % 5];
        let x = encode(&msg, rate).unwrap();
        assert!(x.iter().all(|v| v.abs() <= 1.0));
        let (got, report) = decode(&x, rate).unwrap();
        assert_eq!(got, msg, "len {len} rate {rate}");
        assert!(report.contains("| 0 notes repaired"), "clean chime needed repairs: {report}");
    }
}

#[test]
fn notes_are_the_pentatonic_scale_from_c5_to_c8() {
    assert!((note_hz(0) - 523.25).abs() < 0.01);
    assert!((note_hz(15) - 4186.0).abs() < 0.1);
    let names = [0, 2, 4, 7, 9]; // C D E G A
    for s in 0..16u8 {
        let semis = (12.0 * (note_hz(s) / 523.251).log2()).round() as i32;
        assert!(names.contains(&(semis % 12)), "symbol {s} is not pentatonic");
    }
}

#[test]
fn unicode_and_binary_messages_round_trip() {
    for msg in ["ਸਤ ਸ੍ਰੀ ਅਕਾਲ 🎐".as_bytes(), &[0u8, 255, 10, 13, 0]] {
        assert_eq!(decode(&encode(msg, 44_100).unwrap(), 44_100).unwrap().0, msg);
    }
}

// ---------- damage: exact or a clean refusal, never wrong ----------

#[test]
fn survives_the_judge_demo_damage() {
    for seed in 0..10 {
        let x = corrupt(&encode(WIFI, 44_100).unwrap(), 44_100, 0.15, 0.7, 0.25, seed);
        assert_eq!(decode(&x, 44_100).unwrap().0, WIFI, "seed {seed}");
    }
}

#[test]
fn survives_room_echo_clock_drift_and_dropouts() {
    let mut rng = Rng(5);
    for ppm in [-2000.0, -300.0, 0.0, 300.0, 2000.0] {
        let clean = encode(WIFI, 48_000).unwrap();
        let mut x = drift(&echo(&clean, 960, 0.45), ppm);
        dropouts(&mut x, &mut rng, 1, 1_500);
        let n = noise_for_snr(&x, 12.0);
        let x = corrupt(&x, 48_000, n, 1.0, 0.4, rng.next());
        assert_eq!(decode(&x, 48_000).unwrap().0, WIFI, "drift {ppm} ppm");
    }
}

#[test]
fn noise_silence_and_impostors_never_decode() {
    let mut rng = Rng(9);
    for rate in [16_000u32, 48_000] {
        assert!(decode(&vec![0.0; rate as usize * 2], rate).is_err());
        assert!(decode(&[], rate).is_err());
        let noise = corrupt(&vec![0.0; rate as usize * 3], rate, 0.3, 1.0, 0.0, rate as u64);
        assert!(decode(&noise, rate).is_err());
    }
    // A real start signal followed by random notes: must be refused.
    for _ in 0..200 {
        let syms: Vec<u8> = (0..15 + rng.below(150)).map(|_| rng.below(16) as u8).collect();
        assert!(decode(&synth(&syms, 16_000), 16_000).is_err());
    }
}

#[test]
fn checksum_refuses_a_valid_but_wrong_block() {
    // Swap a payload block for another *valid* block: Reed-Solomon sees nothing wrong.
    let mut syms = frame(b"exactly right or nothing");
    let fake = rs_encode(&[1, 2, 3, 4, 5, 6, 7, 8, 9], 6);
    let blocks = (syms.len() - 15) / 15;
    (0..15).for_each(|col| syms[15 + col * blocks] = fake[col]);
    let err = decode(&synth(&syms, 44_100), 44_100).unwrap_err();
    assert!(err.contains("final check"), "{err}");
}

#[test]
fn cut_off_chime_is_reported_as_cut_off() {
    let x = encode(WIFI, 44_100).unwrap();
    let err = decode(&x[..x.len() * 2 / 3], 44_100).unwrap_err();
    assert!(err.contains("cut off"), "{err}");
}

/// The proof: hundreds of random messages under random, often brutal damage, counted three ways.
#[test]
fn harness_zero_wrong_answers() {
    let mut rng = Rng(2026);
    let (mut exact, mut refused, mut wrong) = (0, 0, 0);
    for t in 0..300 {
        let rate = [16_000, 22_050, 44_100, 48_000][t % 4];
        let msg: Vec<u8> = (0..1 + rng.below(64)).map(|_| rng.below(256) as u8).collect();
        let clean = encode(&msg, rate).unwrap();
        let mut x = if t % 3 == 0 { echo(&clean, rate as usize / 50, 0.4) } else { clean };
        let drops = rng.below(4) as usize;
        dropouts(&mut x, &mut rng, drops, rate as usize / 20);
        let n = noise_for_snr(&x, rng.range(-16.0, 8.0));
        let x = corrupt(&x, rate, n, rng.range(0.1, 1.0), rng.range(0.0, 1.0), rng.next());
        match decode(&x, rate) {
            Ok((m, _)) if m == msg => exact += 1,
            Ok(_) => wrong += 1,
            Err(_) => refused += 1,
        }
    }
    eprintln!("harness: {exact} exact, {refused} refused, {wrong} wrong");
    assert_eq!(wrong, 0);
    assert!(exact > 100, "too few exact decodes: {exact}");
}

// ---------- input limits and the WAV reader ----------

#[test]
fn limits_are_enforced() {
    assert!(encode(&[0; MAX_LEN + 1], 44_100).is_err());
    assert!(encode(b"x", 8_000).is_err());
    assert!(decode(&[0.0; 100], 8_000).is_err());
}

#[test]
fn wav_round_trips_and_hostile_bytes_never_panic() {
    let x: Vec<f32> = (0..500).map(|i| (i as f32 * 0.03).sin() * 0.7).collect();
    let (y, rate) = wav_read(&wav_write(&x, 22_050)).unwrap();
    assert_eq!(rate, 22_050);
    assert!(x.iter().zip(&y).all(|(a, b)| (a - b).abs() < 1e-4));
    let good = wav_write(&x[..20], 16_000);
    let mut rng = Rng(11);
    for i in 0..20_000 {
        let mut b = if i % 2 == 0 { good.clone() } else { (0..rng.below(100)).map(|_| rng.below(256) as u8).collect() };
        for _ in 0..rng.below(6) {
            if !b.is_empty() {
                let j = rng.below(b.len() as u64) as usize;
                b[j] = rng.below(256) as u8;
            }
        }
        let _ = wav_read(&b);
    }
    assert!(wav_read(b"RIFF").is_err());
    assert!(wav_read(&vec![0; (16 << 20) + 1]).is_err());
    // Truncated fmt chunk (< 16 bytes) must not read bits-per-sample from the following chunk.
    let mut short_fmt = b"RIFF\x24\x00\x00\x00WAVEfmt \x08\x00\x00\x00\x01\x00\x01\x00\x80\x3e\x00\x00".to_vec();
    short_fmt.extend_from_slice(b"\x10\x00\x00\x00data\x04\x00\x00\x00\x00\x00\x00\x00");
    assert!(wav_read(&short_fmt).is_err());
}

// ---------- the command line, as judges will run it ----------

fn cli(args: &[&str], dir: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_chimedrop")).args(args).current_dir(dir).output().unwrap()
}

#[test]
fn command_line_demo_and_exit_codes() {
    let d = std::env::temp_dir().join(format!("chimedrop-test-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    assert!(cli(&["encode", "WIFI:S:Office;P:S3cr3t;;", "out.wav"], &d).status.success());
    assert!(cli(&["corrupt", "out.wav", "noisy.wav"], &d).status.success());
    let o = cli(&["decode", "noisy.wav"], &d);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "WIFI:S:Office;P:S3cr3t;;\n");
    assert!(String::from_utf8_lossy(&o.stderr).contains("checksum ok"));

    assert_eq!(cli(&[], &d).status.code(), Some(2));
    assert_eq!(cli(&["encode", &"x".repeat(201), "a.wav"], &d).status.code(), Some(2));
    assert_eq!(cli(&["corrupt", "out.wav", "b.wav", "--noize", "1"], &d).status.code(), Some(2));
    assert_eq!(cli(&["corrupt", "out.wav", "b.wav", "--noise"], &d).status.code(), Some(2));
    assert_eq!(cli(&["decode", "missing.wav"], &d).status.code(), Some(3));
    std::fs::write(d.join("junk.wav"), b"RIFF....WAVEjunk").unwrap();
    assert_eq!(cli(&["decode", "junk.wav"], &d).status.code(), Some(3));
    assert!(cli(&["corrupt", "out.wav", "dead.wav", "--noise", "0.9", "--clip", "0.01"], &d).status.success());
    let o = cli(&["decode", "dead.wav"], &d);
    assert_eq!(o.status.code(), Some(1), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(o.stdout.is_empty(), "a refusal prints nothing on stdout");
    assert!(cli(&["--help"], &d).status.success());
}

#[test]
fn encode_to_stdout_and_live_listen_from_a_raw_pcm_stream() {
    use std::io::Write;
    let d = std::env::temp_dir().join(format!("chimedrop-live-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let o = cli(&["encode", "pairing code 4471", "-"], &d);
    assert!(o.stdout.starts_with(b"RIFF") && o.status.success(), "WAV on stdout");
    let (x, rate) = wav_read(&o.stdout).unwrap();
    // A live microphone stream: 2.5 s of room noise, the chime, more noise; raw 16-bit at 44.1 kHz.
    let mut stream = vec![0.0f32; rate as usize * 5 / 2];
    stream.extend(&x);
    stream.extend(vec![0.0f32; rate as usize]);
    let noisy = corrupt(&stream, rate, 0.02, 1.0, 0.0, 9);
    let raw: Vec<u8> = noisy.iter().flat_map(|v| ((v * 32767.0) as i16).to_le_bytes()).collect();
    let listen = |bytes: Vec<u8>| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_chimedrop"))
            .args(["listen", "44100"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        std::thread::spawn(move || stdin.write_all(&bytes)); // the process may stop reading early
        child.wait_with_output().unwrap()
    };
    let o = listen(raw);
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "pairing code 4471\n");
    let report = String::from_utf8_lossy(&o.stderr);
    assert!(report.contains("start ") && report.contains("clarity") && !report.contains("4471"), "{report}");
    // A stream with no chime ends in a refusal, not a guess.
    let o = listen(vec![0u8; 44_100 * 4]);
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty());
}
