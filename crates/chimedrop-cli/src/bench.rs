//! Adversarial harness: how often is the answer exact, a clean failure, or WRONG?

use chimedrop_core::channel::{apply, Damage};
use chimedrop_core::rng::Rng;
use chimedrop_core::{decode, encode, modem};
use std::time::Instant;

#[derive(Clone, Copy)]
pub enum Level {
    Clean,
    Light,
    Medium,
    Heavy,
    Room,
    Hostile,
    Impostor,
    NoiseOnly,
}

pub const LEVELS: [Level; 8] = [
    Level::Clean,
    Level::Light,
    Level::Medium,
    Level::Heavy,
    Level::Room,
    Level::Hostile,
    Level::Impostor,
    Level::NoiseOnly,
];

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Clean => "clean",
            Level::Light => "light",
            Level::Medium => "medium",
            Level::Heavy => "heavy",
            Level::Room => "room",
            Level::Hostile => "hostile",
            Level::Impostor => "impostor",
            Level::NoiseOnly => "noise-only",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Level::Clean => "no damage",
            Level::Light => "late start, quiet, 15-25 dB SNR",
            Level::Medium => "late start, clipping, 5-12 dB SNR, one 20-50 ms dropout",
            Level::Heavy => "clipping, 0-5 dB SNR, two dropouts, a loud hum",
            Level::Room => "speaker to mic: echoes, clock drift up to 0.2%, 10-20 dB SNR",
            Level::Hostile => "-10 to -2 dB SNR, four long dropouts, hard clipping",
            Level::Impostor => "a real preamble followed by random tones (must never decode)",
            Level::NoiseOnly => "three seconds of noise (must never decode)",
        }
    }

    fn damage(self, rng: &mut Rng) -> Vec<Damage> {
        match self {
            Level::Clean | Level::Impostor | Level::NoiseOnly => vec![],
            Level::Light => vec![
                Damage::Offset(rng.range(0.0, 1.0)),
                Damage::Gain(rng.range(0.2, 1.0)),
                Damage::Noise(rng.range(15.0, 25.0)),
            ],
            Level::Medium => vec![
                Damage::Offset(rng.range(0.0, 1.0)),
                Damage::Clip(rng.range(0.4, 0.8)),
                Damage::Dropouts(1, rng.range(0.02, 0.05)),
                Damage::Noise(rng.range(5.0, 12.0)),
            ],
            Level::Heavy => vec![
                Damage::Offset(rng.range(0.0, 1.0)),
                Damage::Clip(rng.range(0.2, 0.5)),
                Damage::Dropouts(2, rng.range(0.03, 0.08)),
                Damage::Hum(rng.range(0.3, 1.0)),
                Damage::Noise(rng.range(0.0, 5.0)),
            ],
            Level::Room => vec![
                Damage::Offset(rng.range(0.0, 1.0)),
                Damage::Echo {
                    taps: 3,
                    delay: rng.range(0.005, 0.03),
                    decay: rng.range(0.2, 0.5),
                },
                Damage::Drift(rng.range(-2000.0, 2000.0)),
                Damage::Gain(rng.range(0.1, 1.0)),
                Damage::Noise(rng.range(10.0, 20.0)),
            ],
            Level::Hostile => vec![
                Damage::Clip(rng.range(0.1, 0.3)),
                Damage::Dropouts(4, rng.range(0.05, 0.15)),
                Damage::Noise(rng.range(-10.0, -2.0)),
            ],
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct Tally {
    pub trials: u64,
    pub exact: u64,
    pub clean_fail: u64,
    pub wrong: u64,
}

pub struct Summary {
    pub per_level: Vec<(Level, Tally)>,
    pub seconds: f64,
    pub audio_seconds: f64,
}

impl Summary {
    pub fn wrong(&self) -> u64 {
        self.per_level.iter().map(|(_, t)| t.wrong).sum()
    }
    pub fn trials(&self) -> u64 {
        self.per_level.iter().map(|(_, t)| t.trials).sum()
    }
}

const RATES: [u32; 4] = [16_000, 22_050, 44_100, 48_000];

fn one_trial(level: Level, seed: u64) -> (bool, bool, f64) {
    // Returns (exact, wrong, audio seconds).
    let mut rng = Rng::new(seed);
    let sr = RATES[rng.below(RATES.len() as u64) as usize];
    let len = 1 + rng.below(64) as usize;
    let msg: Vec<u8> = (0..len).map(|_| rng.below(256) as u8).collect();
    let audio = match level {
        Level::Impostor => {
            let n = 15 + rng.below(150) as usize;
            let syms: Vec<u8> = (0..n).map(|_| rng.below(16) as u8).collect();
            modem::synthesize(&syms, sr)
        }
        Level::NoiseOnly => (0..sr as usize * 3)
            .map(|_| (rng.gaussian() * 0.3) as f32)
            .collect(),
        _ => match encode(&msg, sr) {
            Ok(pcm) => {
                let d = level.damage(&mut rng);
                apply(&pcm, sr, &d, rng.next_u64())
            }
            Err(_) => return (false, true, 0.0),
        },
    };
    let secs = audio.len() as f64 / f64::from(sr);
    match decode(&audio, sr).result {
        Ok(m) => {
            let should_decode = !matches!(level, Level::Impostor | Level::NoiseOnly);
            if should_decode && m == msg {
                (true, false, secs)
            } else {
                (false, true, secs)
            }
        }
        Err(_) => (false, false, secs),
    }
}

/// Run `trials` per level, spread over all CPU cores. Deterministic for a given seed.
pub fn run(trials_per_level: u64, seed: u64) -> Summary {
    let start = Instant::now();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as u64;
    let mut per_level = Vec::new();
    let mut audio_seconds = 0.0;
    for (li, level) in LEVELS.into_iter().enumerate() {
        let results: Vec<(Tally, f64)> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|w| {
                    scope.spawn(move || {
                        let mut t = Tally::default();
                        let mut secs = 0.0;
                        let mut i = w;
                        while i < trials_per_level {
                            let s = seed
                                .wrapping_mul(0x9E37_79B9)
                                .wrapping_add((li as u64) << 40)
                                .wrapping_add(i);
                            let (exact, wrong, a) = one_trial(level, s);
                            t.trials += 1;
                            secs += a;
                            if exact {
                                t.exact += 1;
                            } else if wrong {
                                t.wrong += 1;
                            } else {
                                t.clean_fail += 1;
                            }
                            i += threads;
                        }
                        (t, secs)
                    })
                })
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        let mut total = Tally::default();
        for (t, s) in results {
            total.trials += t.trials;
            total.exact += t.exact;
            total.clean_fail += t.clean_fail;
            total.wrong += t.wrong;
            audio_seconds += s;
        }
        per_level.push((level, total));
    }
    Summary {
        per_level,
        seconds: start.elapsed().as_secs_f64(),
        audio_seconds,
    }
}
