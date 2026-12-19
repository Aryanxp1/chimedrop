//! Pentatonic MFSK modem: symbols <-> PCM samples.
//!
//! * 16 data tones = C-major pentatonic C5 ..= C8; one tone carries one GF(16) symbol.
//! * Preamble = C4 E4 G4 A4, below the data band, so it cannot be confused with data.
//! * Each symbol is 40 ms: a soft attack, a bell-like decay and a short silent tail.
//! * Detection uses the Goertzel algorithm on the steady part of each symbol.

use std::f64::consts::PI;

/// Symbol duration in seconds.
pub const SYMBOL_SECONDS: f64 = 0.040;
const ATTACK_SECONDS: f64 = 0.002;
const RELEASE_SECONDS: f64 = 0.003;
const TAIL_SECONDS: f64 = 0.004;
const DECAY_TAU_SECONDS: f64 = 0.045;
const WINDOW_START_SECONDS: f64 = 0.003;
const WINDOW_END_SECONDS: f64 = 0.032;
const PAD_SECONDS: f64 = 0.15;
const AMPLITUDE: f64 = 0.8;
/// Minimum mean preamble score to call something a ChimeDrop signal.
pub const SYNC_THRESHOLD: f64 = 0.35;

const PENTATONIC: [i32; 5] = [0, 2, 4, 7, 9];
/// Number of preamble symbols.
pub const PREAMBLE_LEN: usize = 4;
const PREAMBLE_MIDI: [i32; PREAMBLE_LEN] = [60, 64, 67, 69];

fn midi_to_hz(m: i32) -> f64 {
    440.0 * 2f64.powf(f64::from(m - 69) / 12.0)
}

/// Frequency in Hz of data symbol `s` (0..=15).
pub fn data_freq(s: u8) -> f64 {
    let s = i32::from(s.min(15));
    let octave = s / 5;
    let step = PENTATONIC[(s % 5) as usize];
    midi_to_hz(72 + 12 * octave + step)
}

/// Preamble frequencies in Hz.
pub fn preamble_freqs() -> [f64; PREAMBLE_LEN] {
    PREAMBLE_MIDI.map(midi_to_hz)
}

/// Samples per symbol at `sample_rate`.
pub fn symbol_len(sample_rate: u32) -> usize {
    (f64::from(sample_rate) * SYMBOL_SECONDS).round() as usize
}

fn secs(sample_rate: u32, s: f64) -> usize {
    (f64::from(sample_rate) * s).round() as usize
}

fn push_tone(out: &mut Vec<f32>, freq: f64, sample_rate: u32) {
    let sr = f64::from(sample_rate);
    let len = symbol_len(sample_rate);
    let sounding = len - secs(sample_rate, TAIL_SECONDS);
    let attack = secs(sample_rate, ATTACK_SECONDS).max(1);
    let release = secs(sample_rate, RELEASE_SECONDS).max(1);
    for n in 0..len {
        let t = n as f64 / sr;
        let env = if n >= sounding {
            0.0
        } else {
            let a = (n as f64 / attack as f64).min(1.0);
            let r = if n + release > sounding {
                0.5 - 0.5 * (PI * (sounding - n) as f64 / release as f64).cos()
            } else {
                1.0
            };
            a * r * (-t / DECAY_TAU_SECONDS).exp()
        };
        out.push((AMPLITUDE * env * (2.0 * PI * freq * t).sin()) as f32);
    }
}

/// Render preamble + `symbols` to mono PCM in `[-1, 1]`, with short silence on both ends.
pub fn synthesize(symbols: &[u8], sample_rate: u32) -> Vec<f32> {
    let pad = secs(sample_rate, PAD_SECONDS);
    let mut out =
        Vec::with_capacity(2 * pad + (symbols.len() + PREAMBLE_LEN) * symbol_len(sample_rate));
    out.resize(pad, 0.0);
    for f in preamble_freqs() {
        push_tone(&mut out, f, sample_rate);
    }
    for &s in symbols {
        push_tone(&mut out, data_freq(s), sample_rate);
    }
    out.resize(out.len() + pad, 0.0);
    out
}

/// Goertzel power of `freq` in `x`.
fn goertzel(x: &[f32], freq: f64, sample_rate: u32) -> f64 {
    let coeff = 2.0 * (2.0 * PI * freq / f64::from(sample_rate)).cos();
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for &v in x {
        let s0 = f64::from(v) + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0)
}

fn energy(x: &[f32]) -> f64 {
    x.iter().map(|&v| f64::from(v) * f64::from(v)).sum()
}

/// Fraction of the window's energy that sits in `freq` (about 1.0 for a clean tone).
fn tone_fraction(x: &[f32], freq: f64, sample_rate: u32) -> f64 {
    let e = energy(x);
    if e <= 1e-12 || x.is_empty() {
        return 0.0;
    }
    (goertzel(x, freq, sample_rate) / (x.len() as f64 / 2.0 * e)).min(1.0)
}

fn window_bounds(sample_rate: u32) -> (usize, usize) {
    (
        secs(sample_rate, WINDOW_START_SECONDS),
        secs(sample_rate, WINDOW_END_SECONDS),
    )
}

/// Where the preamble starts and how well it matched.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sync {
    /// Sample index of the first preamble symbol.
    pub start: usize,
    /// Mean preamble match in 0..=1.
    pub score: f64,
}

fn preamble_score(samples: &[f32], sample_rate: u32, start: usize) -> f64 {
    let s = symbol_len(sample_rate);
    // Use the whole sounding part: misalignment in either direction then costs score,
    // which gives a sharp peak at the true start.
    let (w0, w1) = (0, s - secs(sample_rate, TAIL_SECONDS));
    let mut total = 0.0;
    for (p, f) in preamble_freqs().into_iter().enumerate() {
        let a = start + p * s + w0;
        let b = start + p * s + w1;
        match samples.get(a..b) {
            Some(w) => total += tone_fraction(w, f, sample_rate),
            None => return 0.0,
        }
    }
    total / PREAMBLE_LEN as f64
}

/// Find up to `max` candidate preamble positions, best first, at least one symbol apart.
pub fn find_preambles(samples: &[f32], sample_rate: u32, max: usize) -> Vec<Sync> {
    let s = symbol_len(sample_rate);
    let span = PREAMBLE_LEN * s;
    if samples.len() < span || s < 8 {
        return Vec::new();
    }
    let coarse = (s / 8).max(1);
    let fine = (s / 64).max(1);
    let mut coarse_hits: Vec<Sync> = (0..=samples.len() - span)
        .step_by(coarse)
        .map(|start| Sync {
            start,
            score: preamble_score(samples, sample_rate, start),
        })
        .filter(|c| c.score >= SYNC_THRESHOLD * 0.6)
        .collect();
    coarse_hits.sort_by(|a, b| b.score.total_cmp(&a.score));

    let mut found: Vec<Sync> = Vec::new();
    for hit in coarse_hits {
        if found.len() >= max {
            break;
        }
        if found.iter().any(|f| f.start.abs_diff(hit.start) < s) {
            continue;
        }
        let lo = hit.start.saturating_sub(coarse);
        let hi = (hit.start + coarse).min(samples.len() - span);
        let best = (lo..=hi)
            .step_by(fine)
            .map(|start| Sync {
                start,
                score: preamble_score(samples, sample_rate, start),
            })
            .max_by(|a, b| a.score.total_cmp(&b.score));
        if let Some(b) = best {
            if b.score >= SYNC_THRESHOLD && !found.iter().any(|f| f.start.abs_diff(b.start) < s) {
                found.push(b);
            }
        }
    }
    found
}

/// Demodulated symbols with per-symbol confidence.
#[derive(Debug, Clone, PartialEq)]
pub struct Demod {
    /// Decided symbols (0..=15).
    pub symbols: Vec<u8>,
    /// 1 - second_best / best, per symbol, in 0..=1.
    pub confidence: Vec<f32>,
    /// Mean share of window energy in the decided tone.
    pub tone_share: f64,
}

/// Read up to `count` data symbols after the preamble at `sync_start`.
/// Stops early (returning fewer symbols) when the audio ends.
pub fn demodulate(samples: &[f32], sample_rate: u32, sync_start: usize, count: usize) -> Demod {
    let s = symbol_len(sample_rate);
    let (w0, w1) = window_bounds(sample_rate);
    let freqs: Vec<f64> = (0..16u8).map(data_freq).collect();
    let mut out = Demod {
        symbols: Vec::with_capacity(count),
        confidence: Vec::with_capacity(count),
        tone_share: 0.0,
    };
    let mut share_sum = 0.0;
    for i in 0..count {
        let base = sync_start + (PREAMBLE_LEN + i) * s;
        let Some(w) = samples.get(base + w0..base + w1) else {
            break;
        };
        let powers: Vec<f64> = freqs.iter().map(|&f| goertzel(w, f, sample_rate)).collect();
        let (mut best, mut second) = (0usize, 0usize);
        for (k, &p) in powers.iter().enumerate() {
            if p > powers[best] {
                best = k;
            }
        }
        if best == 0 {
            second = 1;
        }
        for (k, &p) in powers.iter().enumerate() {
            if k != best && p > powers[second] {
                second = k;
            }
        }
        let conf = if powers[best] > 0.0 {
            1.0 - powers[second] / powers[best]
        } else {
            0.0
        };
        out.symbols.push(best as u8);
        out.confidence.push(conf as f32);
        share_sum += tone_fraction(w, freqs[best], sample_rate);
    }
    if !out.symbols.is_empty() {
        out.tone_share = share_sum / out.symbols.len() as f64;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tones_are_distinct_pentatonic_and_in_band() {
        let f: Vec<f64> = (0..16u8).map(data_freq).collect();
        assert!((f[0] - 523.25).abs() < 0.1, "C5");
        assert!((f[15] - 4186.0).abs() < 1.0, "C8");
        for w in f.windows(2) {
            assert!(w[1] - w[0] > 60.0, "spacing {:?}", w);
        }
        for p in preamble_freqs() {
            assert!(p < f[0] - 60.0);
        }
    }

    #[test]
    fn clean_symbols_round_trip_at_common_rates() {
        let symbols: Vec<u8> = (0..16u8).chain((0..16u8).rev()).collect();
        for sr in [16_000, 22_050, 44_100, 48_000, 96_000] {
            let pcm = synthesize(&symbols, sr);
            assert!(pcm.iter().all(|v| v.abs() <= 1.0));
            let sync = find_preambles(&pcm, sr, 1);
            assert_eq!(sync.len(), 1, "sr {sr}");
            let d = demodulate(&pcm, sr, sync[0].start, symbols.len());
            assert_eq!(d.symbols, symbols, "sr {sr}");
            assert!(d.confidence.iter().all(|&c| c > 0.9), "sr {sr}");
        }
    }

    #[test]
    fn finds_preamble_after_any_offset() {
        let sr = 44_100;
        let pcm = synthesize(&[1, 2, 3], sr);
        for offset in [0usize, 1, 333, 4410, 22_050, 70_001] {
            let mut shifted = vec![0.0f32; offset];
            shifted.extend_from_slice(&pcm);
            let sync = find_preambles(&shifted, sr, 1);
            let expected = offset + secs(sr, PAD_SECONDS);
            assert_eq!(sync.len(), 1);
            let err = sync[0].start.abs_diff(expected);
            assert!(
                err <= symbol_len(sr) / 64 + 1,
                "offset {offset}: sync error {err} samples"
            );
            let d = demodulate(&shifted, sr, sync[0].start, 3);
            assert_eq!(d.symbols, vec![1, 2, 3]);
        }
    }

    #[test]
    fn silence_and_short_input_have_no_preamble() {
        assert!(find_preambles(&vec![0.0; 50_000], 44_100, 3).is_empty());
        assert!(find_preambles(&[0.1; 10], 44_100, 3).is_empty());
        assert!(find_preambles(&[], 44_100, 3).is_empty());
    }
}
