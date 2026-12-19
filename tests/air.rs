//! Over-the-air simulation: speaker, room, microphone. Not counted toward the Sprint limit.
//! A chime goes through a small speaker's frequency response, a reverberant room, a
//! different sample clock, background noise and a recorder, then must decode exactly or
//! be refused.
#![allow(dead_code)]

#[path = "../src/main.rs"]
mod app;

use app::*;
use std::f64::consts::PI;

pub struct Rng(pub u64);
impl Rng {
    pub fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn unit(&mut self) -> f64 {
        (self.bits() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
    pub fn gauss(&mut self) -> f64 {
        (-2.0 * self.unit().max(1e-300).ln()).sqrt() * (2.0 * PI * self.unit()).cos()
    }
}

/// RBJ biquad: high-pass when `high`, else low-pass.
fn biquad(x: &[f64], rate: f64, fc: f64, high: bool) -> Vec<f64> {
    let w = 2.0 * PI * fc / rate;
    let (c, alpha) = (w.cos(), w.sin() / (2.0 * 0.707));
    let (b0, b1) = if high { ((1.0 + c) / 2.0, -(1.0 + c)) } else { ((1.0 - c) / 2.0, 1.0 - c) };
    let (a0, a1, a2) = (1.0 + alpha, -2.0 * c, 1.0 - alpha);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    x.iter()
        .map(|&v| {
            let y = (b0 * v + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2) / a0;
            (x2, x1, y2, y1) = (x1, v, y1, y);
            y
        })
        .collect()
}

/// A room: direct sound plus a sparse, exponentially decaying cloud of reflections.
/// `rt60` is the time for reverberation to fall by 60 dB; `drr_db` is direct-to-reverberant.
fn room(x: &[f64], rate: f64, rt60: f64, drr_db: f64, rng: &mut Rng) -> Vec<f64> {
    let taps = 600;
    let len = (rt60 * rate) as usize;
    let mut rir: Vec<(usize, f64)> = (0..taps)
        .map(|_| {
            let t = rng.unit().powf(1.5) * len as f64; // denser early
            let amp = rng.gauss() * 10f64.powf(-3.0 * t / len as f64);
            ((t as usize).max(1 + (0.002 * rate) as usize), amp)
        })
        .collect();
    let energy: f64 = rir.iter().map(|r| r.1 * r.1).sum();
    let scale = (10f64.powf(-drr_db / 10.0) / energy).sqrt();
    rir.iter_mut().for_each(|r| r.1 *= scale);
    let mut y = x.to_vec();
    y.resize(x.len() + len + 1, 0.0);
    for &(d, a) in &rir {
        for (i, &v) in x.iter().enumerate() {
            y[i + d] += a * v;
        }
    }
    y
}

/// Resample from `from` Hz to `to` Hz with a clock error of `ppm` (linear interpolation).
fn resample(x: &[f64], from: f64, to: f64, ppm: f64) -> Vec<f64> {
    let ratio = from / to * (1.0 + ppm / 1e6);
    (0..(x.len() as f64 / ratio) as usize)
        .map(|i| {
            let p = i as f64 * ratio;
            let j = p as usize;
            let a = x.get(j).copied().unwrap_or(0.0);
            a + (x.get(j + 1).copied().unwrap_or(a) - a) * (p - j as f64)
        })
        .collect()
}

pub struct Air {
    pub speaker_hp: f64,
    pub rt60: f64,
    pub drr_db: f64,
    pub snr_db: f64,
    pub ppm: f64,
    pub mic_rate: u32,
}

/// Play `x` (at `rate`) through speaker, room and microphone; returns the recording.
pub fn over_the_air(x: &[f32], rate: u32, air: &Air, rng: &mut Rng) -> Vec<f32> {
    let sr = f64::from(rate);
    let mut y: Vec<f64> = x.iter().map(|&v| f64::from(v)).collect();
    y = biquad(&biquad(&y, sr, air.speaker_hp, true), sr, air.speaker_hp, true); // 4th-order roll-off
    y = biquad(&y, sr, 7500.0_f64.min(sr * 0.45), false);
    y = room(&y, sr, air.rt60, air.drr_db, rng);
    y = resample(&y, sr, f64::from(air.mic_rate), air.ppm);
    let rms = (y.iter().map(|v| v * v).sum::<f64>() / y.len() as f64).sqrt();
    let sigma = rms / 10f64.powf(air.snr_db / 20.0);
    let lead: Vec<f64> = vec![0.0; (rng.range(0.1, 1.5) * f64::from(air.mic_rate)) as usize];
    let peak = y.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-9);
    let gain = rng.range(0.05, 0.9) / peak; // recorder level, never clipping the signal itself
    lead.iter().chain(&y).map(|v| ((v * gain + sigma * gain * rng.gauss()).clamp(-1.0, 1.0)) as f32).collect()
}

const WIFI: &[u8] = b"WIFI:T:WPA;S:Cafe Guest;P:sunny-mango-42;;";

/// Typical phone-to-phone conditions must decode exactly, every time.
#[test]
fn phone_speaker_in_a_living_room_decodes_exactly() {
    let mut rng = Rng(77);
    for trial in 0..8 {
        let air = Air {
            speaker_hp: rng.range(300.0, 600.0),
            rt60: rng.range(0.2, 0.5),
            drr_db: rng.range(0.0, 6.0),
            snr_db: rng.range(15.0, 30.0),
            ppm: rng.range(-200.0, 200.0),
            mic_rate: [44_100, 48_000][trial % 2],
        };
        let x = over_the_air(&encode(WIFI, 44_100).unwrap(), 44_100, &air, &mut rng);
        let got = decode(&x, air.mic_rate).map(|r| r.0);
        assert_eq!(got.as_deref(), Ok(WIFI), "trial {trial}");
    }
}

/// Harsh rooms may refuse, but must never return a wrong message.
#[test]
fn harsh_rooms_never_return_a_wrong_message() {
    let mut rng = Rng(78);
    let (mut exact, mut wrong) = (0, 0);
    for trial in 0..40 {
        let air = Air {
            speaker_hp: rng.range(300.0, 900.0),
            rt60: rng.range(0.3, 1.0),
            drr_db: rng.range(-6.0, 3.0),
            snr_db: rng.range(0.0, 15.0),
            ppm: rng.range(-1000.0, 1000.0),
            mic_rate: [22_050, 44_100, 48_000][trial % 3],
        };
        let msg: Vec<u8> = (0..8 + rng.bits() % 60).map(|_| (rng.bits() % 256) as u8).collect();
        let x = over_the_air(&encode(&msg, 44_100).unwrap(), 44_100, &air, &mut rng);
        match decode(&x, air.mic_rate) {
            Ok((m, _)) if m == msg => exact += 1,
            Ok(_) => wrong += 1,
            Err(_) => {}
        }
    }
    eprintln!("harsh rooms: {exact}/40 exact, {wrong} wrong");
    assert_eq!(wrong, 0);
}

/// Parameter sweep used to tune the signal (run with --ignored --nocapture).
#[test]
#[ignore]
fn sweep() {
    for (name, hp, rt60, drr, snr) in [
        ("laptop, quiet office", 200.0, 0.3, 6.0, 25.0),
        ("phone, living room", 500.0, 0.4, 3.0, 20.0),
        ("phone, kitchen tiles", 500.0, 0.8, 0.0, 15.0),
        ("phone, cafe noise", 500.0, 0.5, 3.0, 8.0),
        ("phone, across a big room", 600.0, 0.9, -4.0, 10.0),
        ("phone, noisy and far", 700.0, 1.0, -6.0, 3.0),
    ] {
        let mut rng = Rng(1);
        let (mut ok, mut wrong, n) = (0, 0, 40);
        for t in 0..n {
            let air =
                Air { speaker_hp: hp, rt60, drr_db: drr, snr_db: snr, ppm: rng.range(-300.0, 300.0), mic_rate: 48_000 };
            let msg = format!("WIFI:T:WPA;S:Net{t};P:pass-{};;", rng.bits() % 100_000);
            let x = over_the_air(&encode(msg.as_bytes(), 44_100).unwrap(), 44_100, &air, &mut rng);
            match decode(&x, 48_000) {
                Ok((m, _)) if m == msg.as_bytes() => ok += 1,
                Ok(_) => wrong += 1,
                Err(e) => {
                    if t < 3 {
                        eprintln!("   {e}");
                    }
                }
            }
        }
        eprintln!("{name:<28} {ok:>3}/{n} exact  {wrong} wrong");
    }
}
