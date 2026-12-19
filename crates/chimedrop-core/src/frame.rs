//! Frame layout: message bytes <-> GF(16) symbols (one symbol = one tone).
//!
//! ```text
//! [ header codeword: RS(15,5) ][ payload codewords: RS(15,9) x C, interleaved ]
//! header data   = version, profile, len_hi, len_lo, mark
//! payload bytes = message || CRC-32(version, profile, len, message)   (big-endian CRC)
//! ```
//! Payload codewords are sent column by column, so a burst of `B` wrong tones costs each
//! codeword at most `ceil(B / C)` symbols.

use crate::crc32::crc32;
use crate::limits::MAX_MESSAGE_BYTES;
use crate::rs::{ReedSolomon, N};

/// Frame format version carried in the header.
pub const VERSION: u8 = 1;
/// Profile 0: header RS(15,5), payload RS(15,9).
pub const PROFILE_STANDARD: u8 = 0;
const HEADER_MARK: u8 = 0xA;
const HEADER_K: usize = 5;
const PAYLOAD_K: usize = 9;
const CRC_BYTES: usize = 4;

/// Symbols in the header codeword.
pub const HEADER_SYMBOLS: usize = N;

/// Why a frame could not be built or read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    /// Message longer than [`MAX_MESSAGE_BYTES`].
    TooLong,
    /// Header codeword had more damage than RS(15,5) can repair.
    HeaderUnrecoverable,
    /// Header decoded but its fields are not a valid ChimeDrop header.
    BadHeader,
    /// Fewer symbols than the header promises.
    Truncated,
    /// At least one payload codeword could not be repaired.
    PayloadUnrecoverable {
        /// Codewords that failed.
        failed: usize,
        /// Codewords in the frame.
        total: usize,
    },
    /// Every codeword decoded, but the CRC-32 does not match: refuse rather than guess.
    ChecksumMismatch,
}

/// Repair statistics for observability.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameStats {
    /// Tones repaired in the header.
    pub header_fixed: usize,
    /// Tones repaired across payload codewords.
    pub payload_fixed: usize,
    /// Low-confidence tones treated as erasures in retry passes.
    pub erasures_used: usize,
    /// Payload codewords.
    pub codewords: usize,
}

/// Payload codewords needed for a message of `len` bytes.
pub fn codewords_for(len: usize) -> usize {
    let nibbles = 2 * (len + CRC_BYTES);
    nibbles.div_ceil(PAYLOAD_K)
}

/// Total data symbols (header + payload) for a message of `len` bytes.
pub fn symbols_for(len: usize) -> usize {
    HEADER_SYMBOLS + N * codewords_for(len)
}

fn crc_input(len: u8, message: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(message.len() + 3);
    v.extend_from_slice(&[VERSION, PROFILE_STANDARD, len]);
    v.extend_from_slice(message);
    v
}

/// Build the symbol sequence for `message`.
pub fn build(message: &[u8]) -> Result<Vec<u8>, FrameError> {
    if message.len() > MAX_MESSAGE_BYTES {
        return Err(FrameError::TooLong);
    }
    let len = message.len() as u8; // fits: MAX_MESSAGE_BYTES <= 255
    let header_rs = ReedSolomon::new(HEADER_K);
    let payload_rs = ReedSolomon::new(PAYLOAD_K);

    let header = [VERSION, PROFILE_STANDARD, len >> 4, len & 0xF, HEADER_MARK];
    let mut out = header_rs
        .encode(&header)
        .map_err(|_| FrameError::BadHeader)?
        .to_vec();

    let crc = crc32(&crc_input(len, message));
    let mut bytes = message.to_vec();
    bytes.extend_from_slice(&crc.to_be_bytes());
    let mut nibbles: Vec<u8> = bytes.iter().flat_map(|b| [b >> 4, b & 0xF]).collect();
    let c = codewords_for(message.len());
    nibbles.resize(c * PAYLOAD_K, 0);

    let mut codewords = Vec::with_capacity(c);
    for chunk in nibbles.chunks(PAYLOAD_K) {
        codewords.push(
            payload_rs
                .encode(chunk)
                .map_err(|_| FrameError::BadHeader)?,
        );
    }
    for col in 0..N {
        for cw in &codewords {
            out.push(cw[col]);
        }
    }
    Ok(out)
}

/// Decode one codeword: errors only first, then erase the 1, 2, ... least confident symbols.
/// Returns (message symbols, symbols fixed, erasures used).
fn decode_with_retry(
    rs: &ReedSolomon,
    word: &[u8],
    confidence: &[f32],
    accept: impl Fn(&[u8]) -> bool,
) -> Option<(Vec<u8>, usize, usize)> {
    if let Ok(c) = rs.decode(word, &[]) {
        if accept(&c.message) {
            return Some((c.message, c.symbols_fixed, 0));
        }
    }
    let mut order: Vec<usize> = (0..word.len()).collect();
    order.sort_by(|&a, &b| {
        let ca = confidence.get(a).copied().unwrap_or(0.0);
        let cb = confidence.get(b).copied().unwrap_or(0.0);
        ca.total_cmp(&cb)
    });
    for f in 1..=rs.parity() {
        if let Ok(c) = rs.decode(word, &order[..f]) {
            if accept(&c.message) {
                return Some((c.message, c.symbols_fixed, f));
            }
        }
    }
    None
}

/// Read the header from the first [`HEADER_SYMBOLS`] symbols. Returns (length, fixed, erasures).
pub fn read_header(
    symbols: &[u8],
    confidence: &[f32],
) -> Result<(usize, usize, usize), FrameError> {
    if symbols.len() < HEADER_SYMBOLS {
        return Err(FrameError::Truncated);
    }
    let rs = ReedSolomon::new(HEADER_K);
    let valid = |h: &[u8]| {
        h.len() == HEADER_K
            && h[0] == VERSION
            && h[1] == PROFILE_STANDARD
            && h[4] == HEADER_MARK
            && ((h[2] as usize) << 4 | h[3] as usize) <= MAX_MESSAGE_BYTES
    };
    let conf = confidence.get(..HEADER_SYMBOLS).unwrap_or(&[]);
    match decode_with_retry(&rs, &symbols[..HEADER_SYMBOLS], conf, valid) {
        Some((h, fixed, erased)) => Ok((((h[2] as usize) << 4) | h[3] as usize, fixed, erased)),
        None => {
            // Distinguish "unreadable" from "readable but not ours".
            match rs.decode(&symbols[..HEADER_SYMBOLS], &[]) {
                Ok(_) => Err(FrameError::BadHeader),
                Err(_) => Err(FrameError::HeaderUnrecoverable),
            }
        }
    }
}

/// Read the full frame. `symbols` and `confidence` start at the header.
pub fn read(symbols: &[u8], confidence: &[f32]) -> Result<(Vec<u8>, FrameStats), FrameError> {
    let (len, header_fixed, header_erased) = read_header(symbols, confidence)?;
    let c = codewords_for(len);
    let need = symbols_for(len);
    if symbols.len() < need {
        return Err(FrameError::Truncated);
    }
    let rs = ReedSolomon::new(PAYLOAD_K);
    let mut stats = FrameStats {
        header_fixed,
        erasures_used: header_erased,
        codewords: c,
        ..FrameStats::default()
    };
    let mut nibbles = Vec::with_capacity(c * PAYLOAD_K);
    let mut failed = 0;
    for row in 0..c {
        let mut word = [0u8; N];
        let mut conf = [0f32; N];
        for col in 0..N {
            let t = HEADER_SYMBOLS + col * c + row;
            word[col] = symbols[t];
            conf[col] = confidence.get(t).copied().unwrap_or(0.0);
        }
        match decode_with_retry(&rs, &word, &conf, |_| true) {
            Some((m, fixed, erased)) => {
                stats.payload_fixed += fixed;
                stats.erasures_used += erased;
                nibbles.extend_from_slice(&m);
            }
            None => failed += 1,
        }
    }
    if failed > 0 {
        return Err(FrameError::PayloadUnrecoverable { failed, total: c });
    }
    let bytes: Vec<u8> = nibbles
        .chunks(2)
        .take(len + CRC_BYTES)
        .map(|p| (p[0] << 4) | p.get(1).copied().unwrap_or(0))
        .collect();
    if bytes.len() != len + CRC_BYTES {
        return Err(FrameError::Truncated);
    }
    let (message, crc_bytes) = bytes.split_at(len);
    let got = u32::from_be_bytes([crc_bytes[0], crc_bytes[1], crc_bytes[2], crc_bytes[3]]);
    if got != crc32(&crc_input(len as u8, message)) {
        return Err(FrameError::ChecksumMismatch);
    }
    Ok((message.to_vec(), stats))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    fn ones(n: usize) -> Vec<f32> {
        vec![1.0; n]
    }

    #[test]
    fn round_trips_every_length() {
        let mut rng = Rng::new(3);
        for len in 0..=MAX_MESSAGE_BYTES {
            let msg: Vec<u8> = (0..len).map(|_| rng.below(256) as u8).collect();
            let syms = build(&msg).unwrap();
            assert_eq!(syms.len(), symbols_for(len));
            assert!(syms.iter().all(|&s| s < 16));
            let (out, stats) = read(&syms, &ones(syms.len())).unwrap();
            assert_eq!(out, msg);
            assert_eq!(stats.payload_fixed + stats.header_fixed, 0);
        }
    }

    #[test]
    fn rejects_too_long() {
        assert_eq!(build(&[0; MAX_MESSAGE_BYTES + 1]), Err(FrameError::TooLong));
    }

    #[test]
    fn burst_of_wrong_tones_is_spread_and_repaired() {
        let msg = b"WIFI:S:Office;P:S3cr3t;;";
        let mut syms = build(msg).unwrap();
        let c = codewords_for(msg.len());
        // A burst covering 3 full columns hits each codeword exactly 3 times (t = 3).
        for s in syms[HEADER_SYMBOLS..HEADER_SYMBOLS + 3 * c].iter_mut() {
            *s ^= 0x5;
        }
        let (out, stats) = read(&syms, &ones(syms.len())).unwrap();
        assert_eq!(out, msg);
        assert_eq!(stats.payload_fixed, 3 * c);
    }

    #[test]
    fn low_confidence_erasures_extend_repair() {
        let msg = b"pairing code 4471";
        let mut syms = build(msg).unwrap();
        let mut conf = ones(syms.len());
        let c = codewords_for(msg.len());
        // 5 wrong tones in codeword 0: beyond t = 3, but flagged as low confidence.
        for col in 6..11 {
            let t = HEADER_SYMBOLS + col * c;
            syms[t] ^= 0x3;
            conf[t] = 0.01;
        }
        assert!(read(&syms, &ones(syms.len())).is_err());
        let (out, stats) = read(&syms, &conf).unwrap();
        assert_eq!(out, msg);
        assert!(stats.erasures_used >= 4); // 4 erasures + 1 error: 2*1 + 4 <= 6
    }

    #[test]
    fn truncated_and_garbage_inputs_fail_cleanly() {
        let msg = b"hello";
        let syms = build(msg).unwrap();
        let short = &syms[..syms.len() - 1];
        assert_eq!(
            read(short, &ones(short.len())).map(|_| ()),
            Err(FrameError::Truncated)
        );
        assert_eq!(
            read(&syms[..3], &ones(3)).map(|_| ()),
            Err(FrameError::Truncated)
        );

        let mut rng = Rng::new(11);
        let mut wrong = 0;
        for _ in 0..3000 {
            let n = 15 + rng.below(200) as usize;
            let g: Vec<u8> = (0..n).map(|_| rng.below(16) as u8).collect();
            if read(&g, &ones(n)).is_ok() {
                wrong += 1;
            }
        }
        assert_eq!(wrong, 0, "random symbols must never decode");
    }

    #[test]
    fn checksum_catches_a_valid_but_wrong_codeword() {
        // Replace a whole payload codeword with a different *valid* codeword:
        // RS sees no error, so only the CRC can refuse it.
        let msg = b"exactly right or nothing";
        let mut syms = build(msg).unwrap();
        let c = codewords_for(msg.len());
        let rs = ReedSolomon::new(PAYLOAD_K);
        let fake = rs.encode(&[1, 2, 3, 4, 5, 6, 7, 8, 9]).unwrap();
        for col in 0..N {
            syms[HEADER_SYMBOLS + col * c] = fake[col];
        }
        assert_eq!(
            read(&syms, &ones(syms.len())).map(|_| ()),
            Err(FrameError::ChecksumMismatch)
        );
    }
}
