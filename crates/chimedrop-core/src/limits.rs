//! Every input limit in one place. Documented in docs/GUARDRAILS.md.

/// Largest message the encoder accepts, in bytes.
pub const MAX_MESSAGE_BYTES: usize = 200;
/// Lowest supported sample rate in Hz (the top data tone is 4186 Hz).
pub const MIN_SAMPLE_RATE: u32 = 16_000;
/// Highest supported sample rate in Hz.
pub const MAX_SAMPLE_RATE: u32 = 96_000;
/// Largest WAV file the reader accepts, in bytes.
pub const MAX_WAV_BYTES: usize = 16 * 1024 * 1024;
/// Longest audio the decoder will scan, in seconds.
pub const MAX_DECODE_SECONDS: u32 = 60;
/// Most channels a WAV may have (stereo is mixed to mono).
pub const MAX_CHANNELS: u16 = 2;
