//! The public API: message <-> chime, with a decode report for observability.

use std::time::Instant;

use crate::frame::{self, FrameError, HEADER_SYMBOLS};
use crate::limits::{MAX_DECODE_SECONDS, MAX_MESSAGE_BYTES, MAX_SAMPLE_RATE, MIN_SAMPLE_RATE};
use crate::modem;

/// Why a message could not be encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// Message longer than [`MAX_MESSAGE_BYTES`].
    TooLong,
    /// Sample rate outside the supported range.
    SampleRate,
}

impl std::fmt::Display for EncodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLong => write!(f, "message is longer than {MAX_MESSAGE_BYTES} bytes"),
            Self::SampleRate => write!(
                f,
                "sample rate must be between {MIN_SAMPLE_RATE} and {MAX_SAMPLE_RATE} Hz"
            ),
        }
    }
}

impl std::error::Error for EncodeError {}

/// Why a chime could not be decoded. Every variant is a clean refusal, never a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// Sample rate outside the supported range.
    SampleRate,
    /// More audio than [`MAX_DECODE_SECONDS`].
    TooLong,
    /// No ChimeDrop preamble found.
    NoSignal,
    /// The audio stops before the message ends.
    Truncated,
    /// Header too damaged to read.
    HeaderUnrecoverable,
    /// Something chime-like, but not a ChimeDrop header we understand.
    BadHeader,
    /// Some payload codewords were too damaged to repair.
    PayloadUnrecoverable {
        /// Codewords that failed.
        failed: usize,
        /// Codewords in the message.
        total: usize,
    },
    /// Repairs succeeded but the final checksum disagrees: refused rather than risk a wrong answer.
    ChecksumMismatch,
}

impl DecodeError {
    /// Stable machine-readable code (used in JSON and metrics).
    pub fn code(&self) -> &'static str {
        match self {
            Self::SampleRate => "sample_rate",
            Self::TooLong => "audio_too_long",
            Self::NoSignal => "no_signal",
            Self::Truncated => "truncated",
            Self::HeaderUnrecoverable => "header_unrecoverable",
            Self::BadHeader => "bad_header",
            Self::PayloadUnrecoverable { .. } => "payload_unrecoverable",
            Self::ChecksumMismatch => "checksum_mismatch",
        }
    }

    /// A plain sentence telling a person what to try next.
    pub fn hint(&self) -> &'static str {
        match self {
            Self::SampleRate => "This recording's sample rate is not supported. Record at 16 to 96 kHz.",
            Self::TooLong => "The recording is too long. Keep it under a minute.",
            Self::NoSignal => "No chime was heard. Move closer to the speaker and play it again.",
            Self::Truncated => "The chime was cut off. Start listening before it plays and let it finish.",
            Self::HeaderUnrecoverable | Self::PayloadUnrecoverable { .. } => {
                "The chime was too noisy to repair. Try a quieter spot or turn the volume up."
            }
            Self::BadHeader => "This sounds like a chime, but not one ChimeDrop made.",
            Self::ChecksumMismatch => {
                "The chime was damaged and the final check failed, so nothing was returned. Play it again."
            }
        }
    }
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.hint())
    }
}

impl std::error::Error for DecodeError {}

impl From<FrameError> for DecodeError {
    fn from(e: FrameError) -> Self {
        match e {
            FrameError::TooLong | FrameError::BadHeader => Self::BadHeader,
            FrameError::HeaderUnrecoverable => Self::HeaderUnrecoverable,
            FrameError::Truncated => Self::Truncated,
            FrameError::PayloadUnrecoverable { failed, total } => {
                Self::PayloadUnrecoverable { failed, total }
            }
            FrameError::ChecksumMismatch => Self::ChecksumMismatch,
        }
    }
}

/// What the decoder saw and did. Never contains the message itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DecodeReport {
    /// `"ok"` or a [`DecodeError::code`].
    pub outcome: &'static str,
    /// Input sample rate.
    pub sample_rate: u32,
    /// Input length in seconds.
    pub audio_seconds: f64,
    /// Preamble candidates tried.
    pub sync_candidates: usize,
    /// Where the accepted (or last tried) preamble starts, in ms.
    pub sync_offset_ms: f64,
    /// Preamble match, 0..1.
    pub sync_score: f64,
    /// Estimated tone-to-rest ratio over data symbols, in dB.
    pub snr_db: f64,
    /// Data symbols read.
    pub symbols: usize,
    /// Tones repaired by Reed-Solomon.
    pub symbols_corrected: usize,
    /// Low-confidence tones used as erasures.
    pub erasures_used: usize,
    /// Payload codewords.
    pub codewords: usize,
    /// Payload codewords that could not be repaired.
    pub codewords_failed: usize,
    /// Message length in bytes (0 on failure).
    pub message_len: usize,
    /// Microseconds spent finding the preamble.
    pub sync_us: u64,
    /// Microseconds spent demodulating and repairing.
    pub decode_us: u64,
}

impl DecodeReport {
    /// Compact JSON (all values are numbers or fixed codes, so no escaping is needed).
    pub fn to_json(&self) -> String {
        format!(
            concat!(
                "{{\"outcome\":\"{}\",\"sample_rate\":{},\"audio_seconds\":{:.3},",
                "\"sync_candidates\":{},\"sync_offset_ms\":{:.1},\"sync_score\":{:.3},",
                "\"snr_db\":{:.1},\"symbols\":{},\"symbols_corrected\":{},\"erasures_used\":{},",
                "\"codewords\":{},\"codewords_failed\":{},\"message_len\":{},",
                "\"timings_us\":{{\"sync\":{},\"decode\":{}}}}}"
            ),
            self.outcome,
            self.sample_rate,
            self.audio_seconds,
            self.sync_candidates,
            self.sync_offset_ms,
            self.sync_score,
            self.snr_db,
            self.symbols,
            self.symbols_corrected,
            self.erasures_used,
            self.codewords,
            self.codewords_failed,
            self.message_len,
            self.sync_us,
            self.decode_us
        )
    }
}

/// Result of [`decode`]: the message or a clean error, plus a report either way.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodeOutcome {
    /// Exact message bytes, or why there are none.
    pub result: Result<Vec<u8>, DecodeError>,
    /// What happened.
    pub report: DecodeReport,
}

fn rate_ok(sample_rate: u32) -> bool {
    (MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate)
}

/// Encode `message` into mono PCM samples in `[-1, 1]`.
pub fn encode(message: &[u8], sample_rate: u32) -> Result<Vec<f32>, EncodeError> {
    if !rate_ok(sample_rate) {
        return Err(EncodeError::SampleRate);
    }
    let symbols = frame::build(message).map_err(|_| EncodeError::TooLong)?;
    Ok(modem::synthesize(&symbols, sample_rate))
}

/// Length in seconds of the chime for a message of `len` bytes.
pub fn duration_seconds(len: usize) -> f64 {
    let symbols = modem::PREAMBLE_LEN + frame::symbols_for(len);
    symbols as f64 * modem::SYMBOL_SECONDS + 0.3
}

const MAX_SYNC_CANDIDATES: usize = 3;

/// `Instant::now()` panics on wasm32-unknown-unknown, so timings are skipped there.
fn start_clock() -> Option<Instant> {
    if cfg!(target_family = "wasm") {
        None
    } else {
        Some(Instant::now())
    }
}

fn micros(t: Option<Instant>) -> u64 {
    t.map_or(0, |t| t.elapsed().as_micros() as u64)
}

/// Decode mono PCM. Returns the exact message or a typed error, never a guess.
pub fn decode(samples: &[f32], sample_rate: u32) -> DecodeOutcome {
    let mut report = DecodeReport {
        outcome: "ok",
        sample_rate,
        ..DecodeReport::default()
    };
    let finish = |mut report: DecodeReport, result: Result<Vec<u8>, DecodeError>| {
        report.outcome = match &result {
            Ok(m) => {
                report.message_len = m.len();
                "ok"
            }
            Err(e) => e.code(),
        };
        DecodeOutcome { result, report }
    };
    if !rate_ok(sample_rate) {
        return finish(report, Err(DecodeError::SampleRate));
    }
    report.audio_seconds = samples.len() as f64 / f64::from(sample_rate);
    if samples.len() > MAX_DECODE_SECONDS as usize * sample_rate as usize {
        return finish(report, Err(DecodeError::TooLong));
    }

    let t0 = start_clock();
    let candidates = modem::find_preambles(samples, sample_rate, MAX_SYNC_CANDIDATES);
    report.sync_us = micros(t0);
    report.sync_candidates = candidates.len();
    if candidates.is_empty() {
        return finish(report, Err(DecodeError::NoSignal));
    }

    let t1 = start_clock();
    let mut last_err = DecodeError::NoSignal;
    let mut best_rank = 0usize;
    for sync in candidates {
        report.sync_offset_ms = sync.start as f64 * 1000.0 / f64::from(sample_rate);
        report.sync_score = sync.score;
        // Read the header first to learn how many symbols follow.
        let head = modem::demodulate(samples, sample_rate, sync.start, HEADER_SYMBOLS);
        let len = match frame::read_header(&head.symbols, &head.confidence) {
            Ok((len, _, _)) => len,
            Err(e) => {
                let e = DecodeError::from(e);
                if rank(e) >= best_rank {
                    best_rank = rank(e);
                    last_err = e;
                }
                continue;
            }
        };
        let demod = modem::demodulate(samples, sample_rate, sync.start, frame::symbols_for(len));
        report.symbols = demod.symbols.len();
        let share = demod.tone_share.clamp(1e-4, 1.0 - 1e-4);
        report.snr_db = 10.0 * (share / (1.0 - share)).log10();
        match frame::read(&demod.symbols, &demod.confidence) {
            Ok((message, stats)) => {
                report.symbols_corrected = stats.header_fixed + stats.payload_fixed;
                report.erasures_used = stats.erasures_used;
                report.codewords = stats.codewords;
                report.decode_us = micros(t1);
                return finish(report, Ok(message));
            }
            Err(e) => {
                report.codewords = frame::codewords_for(len);
                if let FrameError::PayloadUnrecoverable { failed, .. } = e {
                    report.codewords_failed = failed;
                }
                let e = DecodeError::from(e);
                if rank(e) >= best_rank {
                    best_rank = rank(e);
                    last_err = e;
                }
            }
        }
    }
    report.decode_us = micros(t1);
    finish(report, Err(last_err))
}

/// How far decoding got, so the most informative error is reported.
fn rank(e: DecodeError) -> usize {
    match e {
        DecodeError::SampleRate | DecodeError::TooLong | DecodeError::NoSignal => 0,
        DecodeError::BadHeader => 1,
        DecodeError::HeaderUnrecoverable => 2,
        DecodeError::Truncated => 3,
        DecodeError::PayloadUnrecoverable { .. } => 4,
        DecodeError::ChecksumMismatch => 5,
    }
}
