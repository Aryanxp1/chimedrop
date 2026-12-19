//! ChimeDrop: turn a short message into a pentatonic chime and back, exactly or not at all.
//!
//! ```
//! let pcm = chimedrop_core::encode(b"WIFI:S:Cafe;P:hunter2;;", 44_100).unwrap();
//! let out = chimedrop_core::decode(&pcm, 44_100);
//! assert_eq!(out.result.unwrap(), b"WIFI:S:Cafe;P:hunter2;;");
//! ```
//!
//! A message is returned only when every Reed-Solomon codeword decodes **and** the
//! CRC-32 over header and payload matches. Anything else is a typed [`DecodeError`].
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod channel;
mod codec;
pub mod crc32;
pub mod frame;
pub mod gf16;
pub mod limits;
pub mod modem;
pub mod rng;
pub mod rs;
pub mod wav;

pub use codec::{
    decode, duration_seconds, encode, DecodeError, DecodeOutcome, DecodeReport, EncodeError,
};
