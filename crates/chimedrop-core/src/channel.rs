//! Deterministic damage harness: what a chime suffers between speaker and microphone.

use crate::rng::Rng;

/// One kind of damage. Apply a list of them in order with [`apply`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Damage {
    /// Prepend this many seconds of low background noise (start offset).
    Offset(f64),
    /// Multiply by this gain (quiet or loud recording).
    Gain(f64),
    /// Add white Gaussian noise at this SNR in dB, relative to the signal's RMS.
    Noise(f64),
    /// Hard-clip at this fraction of the peak (0..1].
    Clip(f64),
    /// Zero out this many random spans of the given length in seconds.
    Dropouts(usize, f64),
    /// Add a steady interfering tone at a random audible frequency with this relative amplitude.
    Hum(f64),
    /// Room echo: `taps` reflections, each `delay` seconds after the last and `decay` times as loud.
    Echo {
        /// Number of reflections.
        taps: usize,
        /// Seconds between reflections.
        delay: f64,
        /// Loudness of each reflection relative to the previous one (0..1).
        decay: f64,
    },
    /// Clock mismatch between speaker and microphone, in parts per million (resampled).
    Drift(f64),
}

fn rms(x: &[f32]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

/// Apply `damage` in order to `samples`, using `seed` for every random choice.
pub fn apply(samples: &[f32], sample_rate: u32, damage: &[Damage], seed: u64) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    let sr = f64::from(sample_rate);
    let mut x = samples.to_vec();
    for d in damage {
        match *d {
            Damage::Offset(secs) => {
                let n = (secs.max(0.0) * sr) as usize;
                let level = rms(&x) * 0.01;
                let mut pre: Vec<f32> = (0..n).map(|_| (rng.gaussian() * level) as f32).collect();
                pre.extend_from_slice(&x);
                x = pre;
            }
            Damage::Gain(g) => x.iter_mut().for_each(|v| *v = (f64::from(*v) * g) as f32),
            Damage::Noise(snr_db) => {
                let sigma = rms(&x) / 10f64.powf(snr_db / 20.0);
                for v in x.iter_mut() {
                    *v = (f64::from(*v) + rng.gaussian() * sigma) as f32;
                }
            }
            Damage::Clip(frac) => {
                let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                let lim = (f64::from(peak) * frac.clamp(0.01, 1.0)) as f32;
                x.iter_mut().for_each(|v| *v = v.clamp(-lim, lim));
            }
            Damage::Dropouts(count, secs) => {
                let n = (secs.max(0.0) * sr) as usize;
                for _ in 0..count {
                    if x.len() > n {
                        let start = rng.below((x.len() - n) as u64) as usize;
                        x[start..start + n].iter_mut().for_each(|v| *v = 0.0);
                    }
                }
            }
            Damage::Hum(rel) => {
                let f = rng.range(100.0, 4000.0);
                let a = rms(&x) * rel * std::f64::consts::SQRT_2;
                for (i, v) in x.iter_mut().enumerate() {
                    let t = i as f64 / sr;
                    *v = (f64::from(*v) + a * (2.0 * std::f64::consts::PI * f * t).sin()) as f32;
                }
            }
            Damage::Echo { taps, delay, decay } => {
                let d = (delay.max(0.0) * sr) as usize;
                if d > 0 {
                    let src = x.clone();
                    let mut gain = 1.0;
                    for k in 1..=taps.min(16) {
                        gain *= decay.clamp(0.0, 0.99);
                        let shift = k * d;
                        for i in shift..x.len() {
                            x[i] += (f64::from(src[i - shift]) * gain) as f32;
                        }
                    }
                    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                    if peak > 1.0 {
                        x.iter_mut().for_each(|v| *v /= peak);
                    }
                }
            }
            Damage::Drift(ppm) => {
                let ratio = 1.0 + ppm.clamp(-50_000.0, 50_000.0) / 1e6;
                let n = (x.len() as f64 / ratio) as usize;
                x = (0..n)
                    .map(|i| {
                        let pos = i as f64 * ratio;
                        let j = pos.floor() as usize;
                        let f = (pos - j as f64) as f32;
                        let a = x.get(j).copied().unwrap_or(0.0);
                        let b = x.get(j + 1).copied().unwrap_or(a);
                        a + (b - a) * f
                    })
                    .collect();
            }
        }
    }
    // Keep the result a valid audio signal.
    x.iter_mut().for_each(|v| *v = v.clamp(-1.0, 1.0));
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_for_a_seed() {
        let x: Vec<f32> = (0..2000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        let d = [
            Damage::Offset(0.01),
            Damage::Noise(5.0),
            Damage::Clip(0.5),
            Damage::Dropouts(2, 0.002),
        ];
        assert_eq!(apply(&x, 16_000, &d, 9), apply(&x, 16_000, &d, 9));
        assert_ne!(apply(&x, 16_000, &d, 9), apply(&x, 16_000, &d, 10));
        assert_eq!(apply(&x, 16_000, &d, 9).len(), x.len() + 160);
    }
}
