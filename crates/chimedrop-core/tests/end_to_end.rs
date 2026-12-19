//! End-to-end: encode -> damage -> decode. The result must be exact or a clean error.
#![allow(clippy::unwrap_used)]

use chimedrop_core::channel::{apply, Damage};
use chimedrop_core::rng::Rng;
use chimedrop_core::{decode, encode, DecodeError};

const MSG: &[u8] = b"WIFI:S:Office;P:S3cr3t;;";

fn roundtrip(msg: &[u8], sr: u32, damage: &[Damage], seed: u64) -> Result<Vec<u8>, DecodeError> {
    let pcm = encode(msg, sr).unwrap();
    let rx = apply(&pcm, sr, damage, seed);
    decode(&rx, sr).result
}

#[test]
fn clean_round_trip_text_and_binary() {
    for sr in [16_000, 44_100, 48_000] {
        assert_eq!(roundtrip(MSG, sr, &[], 1).unwrap(), MSG);
        assert_eq!(roundtrip(b"", sr, &[], 1).unwrap(), b"");
        let bin: Vec<u8> = (0..=255u8).take(200).collect();
        assert_eq!(roundtrip(&bin, sr, &[], 1).unwrap(), bin);
        let utf8 = "नमस्ते ਸਤ ਸ੍ਰੀ ਅਕਾਲ 🎐".as_bytes();
        assert_eq!(roundtrip(utf8, sr, &[], 1).unwrap(), utf8);
    }
}

#[test]
fn survives_the_explainer_demo_damage() {
    // Noise, distortion and a late start, as in the 2-minute judge demo.
    let d = [
        Damage::Offset(0.7),
        Damage::Gain(0.4),
        Damage::Clip(0.5),
        Damage::Noise(6.0),
    ];
    for seed in 0..10 {
        assert_eq!(
            roundtrip(MSG, 44_100, &d, seed).unwrap(),
            MSG,
            "seed {seed}"
        );
    }
}

#[test]
fn survives_dropouts_and_hum() {
    let d = [
        Damage::Dropouts(2, 0.05),
        Damage::Hum(0.5),
        Damage::Noise(10.0),
    ];
    let mut ok = 0;
    for seed in 0..20 {
        if let Ok(m) = roundtrip(MSG, 48_000, &d, seed) {
            assert_eq!(m, MSG, "seed {seed}");
            ok += 1;
        }
    }
    assert!(ok >= 18, "only {ok}/20 decoded");
}

#[test]
fn survives_room_echo_and_clock_drift() {
    // A speaker-to-microphone path: reflections, mismatched clocks, background noise.
    for (seed, ppm) in [
        (1u64, -2000.0),
        (2, -300.0),
        (3, 0.0),
        (4, 300.0),
        (5, 2000.0),
    ] {
        let d = [
            Damage::Offset(0.3),
            Damage::Echo {
                taps: 3,
                delay: 0.02,
                decay: 0.45,
            },
            Damage::Drift(ppm),
            Damage::Noise(12.0),
        ];
        assert_eq!(
            roundtrip(MSG, 48_000, &d, seed).unwrap(),
            MSG,
            "drift {ppm} ppm"
        );
    }
}

#[test]
fn never_returns_a_wrong_message_under_heavy_damage() {
    let mut rng = Rng::new(2024);
    let mut wrong = 0;
    let mut ok = 0;
    let trials = 150;
    for t in 0..trials {
        let len = 1 + rng.below(40) as usize;
        let msg: Vec<u8> = (0..len).map(|_| rng.below(256) as u8).collect();
        let snr = rng.range(-8.0, 4.0);
        let d = [
            Damage::Offset(rng.range(0.0, 0.5)),
            Damage::Clip(rng.range(0.1, 1.0)),
            Damage::Dropouts(rng.below(4) as usize, rng.range(0.01, 0.12)),
            Damage::Noise(snr),
        ];
        match roundtrip(&msg, 16_000, &d, t) {
            Ok(m) if m == msg => ok += 1,
            Ok(_) => wrong += 1,
            Err(_) => {}
        }
    }
    assert_eq!(wrong, 0);
    assert!(ok > 0, "heavy damage should still decode sometimes");
}

#[test]
fn noise_and_silence_are_not_messages() {
    let mut rng = Rng::new(99);
    for sr in [16_000u32, 44_100] {
        let noise: Vec<f32> = (0..sr as usize * 3)
            .map(|_| (rng.gaussian() * 0.3) as f32)
            .collect();
        assert!(decode(&noise, sr).result.is_err());
        assert_eq!(
            decode(&vec![0.0; sr as usize], sr).result,
            Err(DecodeError::NoSignal)
        );
        assert_eq!(decode(&[], sr).result, Err(DecodeError::NoSignal));
    }
}

#[test]
fn truncated_chime_is_reported_as_truncated() {
    let pcm = encode(MSG, 44_100).unwrap();
    let cut = &pcm[..pcm.len() * 2 / 3];
    assert_eq!(decode(cut, 44_100).result, Err(DecodeError::Truncated));
}

#[test]
fn limits_are_enforced() {
    assert!(encode(&[0u8; 201], 44_100).is_err());
    assert!(encode(b"x", 8_000).is_err());
    assert_eq!(
        decode(&[0.0; 100], 8_000).result,
        Err(DecodeError::SampleRate)
    );
    let long = vec![0.0f32; 16_000 * 61];
    assert_eq!(decode(&long, 16_000).result, Err(DecodeError::TooLong));
}

#[test]
fn report_never_contains_the_message() {
    let secret = b"hunter2-very-secret";
    let pcm = encode(secret, 44_100).unwrap();
    let out = decode(&pcm, 44_100);
    let json = out.report.to_json();
    assert!(!json.contains("hunter2"));
    assert!(json.contains("\"outcome\":\"ok\""));
    assert_eq!(out.report.message_len, secret.len());
}

#[test]
fn two_messages_in_one_recording_yield_one_exact_message() {
    let a = encode(b"first", 44_100).unwrap();
    let b = encode(b"second", 44_100).unwrap();
    let mut both = a.clone();
    both.extend_from_slice(&b);
    let m = decode(&both, 44_100).result.unwrap();
    assert!(m == b"first" || m == b"second");
}
