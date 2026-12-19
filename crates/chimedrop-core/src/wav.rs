//! Strict, bounded WAV reader and 16-bit PCM writer.
//!
//! Reads PCM 8/16/24/32-bit integer and 32-bit float, mono or stereo (mixed to mono),
//! including WAVE_FORMAT_EXTENSIBLE. Everything else is a typed error, never a panic.

use crate::limits::{MAX_CHANNELS, MAX_SAMPLE_RATE, MAX_WAV_BYTES, MIN_SAMPLE_RATE};

/// Why a WAV file could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavError {
    /// File is larger than [`MAX_WAV_BYTES`].
    TooLarge,
    /// Not a RIFF/WAVE file, or a chunk runs past the end.
    Malformed,
    /// Valid WAV in a format we do not read (codec, bit depth, channels).
    Unsupported,
    /// Sample rate outside the supported range.
    SampleRate,
    /// No `data` chunk or no samples.
    NoAudio,
}

/// Decoded audio: mono samples in `[-1, 1]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Audio {
    /// Samples per second.
    pub sample_rate: u32,
    /// Mono samples.
    pub samples: Vec<f32>,
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// Parse a WAV file from bytes.
pub fn read(bytes: &[u8]) -> Result<Audio, WavError> {
    if bytes.len() > MAX_WAV_BYTES {
        return Err(WavError::TooLarge);
    }
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(WavError::Malformed);
    }
    let mut pos = 12usize;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32_at(bytes, pos + 4).ok_or(WavError::Malformed)? as usize;
        let body_start = pos + 8;
        let body_end = body_start.checked_add(size).ok_or(WavError::Malformed)?;
        // Some writers put a too-large size on the final data chunk; clamp it.
        let body = if id == b"data" {
            &bytes[body_start..body_end.min(bytes.len())]
        } else {
            bytes.get(body_start..body_end).ok_or(WavError::Malformed)?
        };
        if id == b"fmt " {
            let mut tag = u16_at(body, 0).ok_or(WavError::Malformed)?;
            let channels = u16_at(body, 2).ok_or(WavError::Malformed)?;
            let rate = u32_at(body, 4).ok_or(WavError::Malformed)?;
            let bits = u16_at(body, 14).ok_or(WavError::Malformed)?;
            if tag == 0xFFFE {
                tag = u16_at(body, 24).ok_or(WavError::Malformed)?;
            }
            fmt = Some((tag, channels, rate, bits));
        } else if id == b"data" {
            data = Some(body);
        }
        // Chunks are padded to even sizes.
        pos = body_end.saturating_add(size & 1);
    }
    let (tag, channels, rate, bits) = fmt.ok_or(WavError::Malformed)?;
    let data = data.ok_or(WavError::NoAudio)?;
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&rate) {
        return Err(WavError::SampleRate);
    }
    if channels == 0 || channels > MAX_CHANNELS {
        return Err(WavError::Unsupported);
    }
    let width = match (tag, bits) {
        (1, 8) => 1,
        (1, 16) => 2,
        (1, 24) => 3,
        (1, 32) | (3, 32) => 4,
        _ => return Err(WavError::Unsupported),
    };
    let frame = width * channels as usize;
    let frames = data.len() / frame;
    if frames == 0 {
        return Err(WavError::NoAudio);
    }
    let mut samples = Vec::with_capacity(frames);
    for f in data.chunks_exact(frame) {
        let mut acc = 0.0f32;
        for c in f.chunks_exact(width) {
            acc += match (tag, width) {
                (1, 1) => (f32::from(c[0]) - 128.0) / 128.0,
                (1, 2) => f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0,
                (1, 3) => (i32::from_le_bytes([0, c[0], c[1], c[2]]) >> 8) as f32 / 8_388_608.0,
                (1, 4) => i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f32 / 2_147_483_648.0,
                _ => {
                    let v = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                    if v.is_finite() {
                        v.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    }
                }
            };
        }
        samples.push(acc / f32::from(channels));
    }
    Ok(Audio {
        sample_rate: rate,
        samples,
    })
}

/// Write mono 16-bit PCM WAV. Samples are clamped to `[-1, 1]`.
pub fn write(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn write_then_read_is_identity_within_quantisation() {
        let samples: Vec<f32> = (0..1000).map(|i| ((i as f32) * 0.01).sin() * 0.9).collect();
        let a = read(&write(&samples, 44_100)).unwrap();
        assert_eq!(a.sample_rate, 44_100);
        assert_eq!(a.samples.len(), samples.len());
        for (x, y) in a.samples.iter().zip(&samples) {
            assert!((x - y).abs() < 1.0 / 10_000.0);
        }
    }

    #[test]
    fn random_bytes_never_panic() {
        let mut rng = Rng::new(5);
        let good = write(&[0.1, -0.2, 0.3], 16_000);
        for i in 0..20_000 {
            let mut b = if i % 2 == 0 {
                good.clone()
            } else {
                (0..rng.below(120)).map(|_| rng.below(256) as u8).collect()
            };
            for _ in 0..rng.below(6) {
                if !b.is_empty() {
                    let j = rng.below(b.len() as u64) as usize;
                    b[j] = rng.below(256) as u8;
                }
            }
            let _ = read(&b);
        }
    }

    #[test]
    fn typed_errors_for_bad_inputs() {
        assert_eq!(read(b"nope"), Err(WavError::Malformed));
        assert_eq!(read(&vec![0u8; MAX_WAV_BYTES + 1]), Err(WavError::TooLarge));
        assert_eq!(read(&write(&[0.0; 10], 8_000)), Err(WavError::SampleRate));
        assert_eq!(read(&write(&[], 44_100)), Err(WavError::NoAudio));
        let mut stereo24 = write(&[0.0; 10], 44_100);
        stereo24[34] = 12; // 12-bit samples: unsupported
        assert_eq!(read(&stereo24), Err(WavError::Unsupported));
    }

    #[test]
    fn stereo_is_mixed_to_mono() {
        let mut w = write(&[0.5, 0.5], 44_100);
        w[22] = 2; // channels = 2: the two samples become one stereo frame
        w[32] = 4; // block align
        let a = read(&w).unwrap();
        assert_eq!(a.samples.len(), 1);
        assert!((a.samples[0] - 0.5).abs() < 1e-3);
    }
}
