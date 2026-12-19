//! Browser bindings: raw `extern "C"` exports, no generator crates.
//!
//! Protocol (see `web/chimedrop.js`):
//! 1. JS calls `cd_alloc(n)` and writes input bytes (or f32 samples) there.
//! 2. JS calls `cd_encode` / `cd_decode`, which consume and free the input buffer.
//! 3. Results wait in a thread-local buffer read with `cd_out_ptr` / `cd_out_len`.
//!
//! This is the only crate in the workspace allowed to use `unsafe`, and only to turn a
//! (pointer, length) pair from JavaScript into a Rust value. Lengths are checked against
//! the core limits before any memory is touched.

use std::cell::RefCell;

use chimedrop_core::limits::{MAX_DECODE_SECONDS, MAX_MESSAGE_BYTES, MAX_SAMPLE_RATE};

thread_local! {
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

const MAX_SAMPLES: usize = MAX_DECODE_SECONDS as usize * MAX_SAMPLE_RATE as usize;
const MAX_ALLOC: usize = MAX_SAMPLES * 4;

fn set_out(bytes: Vec<u8>) {
    OUT.with(|o| *o.borrow_mut() = bytes);
}

/// Allocate `len` bytes for JS to fill. Returns null when `len` is 0 or over the limit.
#[no_mangle]
pub extern "C" fn cd_alloc(len: usize) -> *mut u8 {
    if len == 0 || len > MAX_ALLOC {
        return std::ptr::null_mut();
    }
    let mut v = vec![0u8; len];
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Take back a buffer from [`cd_alloc`].
///
/// # Safety
/// `ptr` must come from `cd_alloc(len)` with the same `len`, and must not be used again.
#[no_mangle]
pub unsafe extern "C" fn cd_free(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 || len > MAX_ALLOC {
        return;
    }
    // SAFETY: caller guarantees ptr/len came from cd_alloc, which built a Vec with
    // capacity == len == length.
    drop(unsafe { Vec::from_raw_parts(ptr, len, len) });
}

/// Pointer to the last result.
#[no_mangle]
pub extern "C" fn cd_out_ptr() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

/// Length in bytes of the last result.
#[no_mangle]
pub extern "C" fn cd_out_len() -> usize {
    OUT.with(|o| o.borrow().len())
}

/// Encode `len` message bytes at `ptr` (a `cd_alloc` buffer, freed here).
/// On success the result is little-endian f32 samples and the return value is the
/// sample count. Errors: -1 message too long, -2 bad sample rate, -3 bad buffer.
///
/// # Safety
/// `ptr` must come from `cd_alloc(len)`.
#[no_mangle]
pub unsafe extern "C" fn cd_encode(ptr: *mut u8, len: usize, sample_rate: u32) -> i32 {
    if ptr.is_null() || len > MAX_MESSAGE_BYTES {
        // SAFETY: same contract as cd_free.
        unsafe { cd_free(ptr, len) };
        return if ptr.is_null() { -3 } else { -1 };
    }
    // SAFETY: ptr/len came from cd_alloc(len) (contract), so they own `len` initialised bytes.
    let msg = unsafe { Vec::from_raw_parts(ptr, len, len) };
    encode_bytes(&msg, sample_rate)
}

/// Encode an empty message (cd_alloc refuses zero-length buffers).
#[no_mangle]
pub extern "C" fn cd_encode_empty(sample_rate: u32) -> i32 {
    encode_bytes(&[], sample_rate)
}

fn encode_bytes(msg: &[u8], sample_rate: u32) -> i32 {
    match chimedrop_core::encode(msg, sample_rate) {
        Ok(pcm) => {
            let n = pcm.len();
            set_out(pcm.iter().flat_map(|s| s.to_le_bytes()).collect());
            i32::try_from(n).unwrap_or(-3)
        }
        Err(chimedrop_core::EncodeError::TooLong) => -1,
        Err(chimedrop_core::EncodeError::SampleRate) => -2,
    }
}

/// Tone sequence for `len` message bytes at `ptr` (a `cd_alloc` buffer, freed here), for
/// the page's chime animation: preamble tones are 16..=19, data tones 0..=15.
/// Returns the tone count, or -1 when the message is too long, -3 on a bad buffer.
///
/// # Safety
/// `ptr` must come from `cd_alloc(len)`, or be null with `len == 0` for an empty message.
#[no_mangle]
pub unsafe extern "C" fn cd_tones(ptr: *mut u8, len: usize) -> i32 {
    let msg = if ptr.is_null() {
        if len != 0 {
            return -3;
        }
        Vec::new()
    } else if len > MAX_MESSAGE_BYTES {
        // SAFETY: same contract as cd_free.
        unsafe { cd_free(ptr, len) };
        return -1;
    } else {
        // SAFETY: ptr/len came from cd_alloc(len) (contract).
        unsafe { Vec::from_raw_parts(ptr, len, len) }
    };
    match chimedrop_core::frame::build(&msg) {
        Ok(symbols) => {
            let mut tones: Vec<u8> = (16..16 + chimedrop_core::modem::PREAMBLE_LEN as u8).collect();
            tones.extend_from_slice(&symbols);
            let n = tones.len();
            set_out(tones);
            i32::try_from(n).unwrap_or(-3)
        }
        Err(_) => -1,
    }
}

/// Decode `count` f32 samples at `ptr` (a `cd_alloc(count * 4)` buffer, freed here).
/// The result is a UTF-8 JSON object: `{"ok":true,"hex":...,"report":{...}}` or
/// `{"ok":false,"error":...,"hint":...,"report":{...}}`. Returns its length, or -3.
///
/// # Safety
/// `ptr` must come from `cd_alloc(count * 4)`.
#[no_mangle]
pub unsafe extern "C" fn cd_decode(ptr: *mut u8, count: usize, sample_rate: u32) -> i32 {
    let Some(bytes_len) = count.checked_mul(4).filter(|&b| b > 0 && b <= MAX_ALLOC) else {
        return -3;
    };
    if ptr.is_null() {
        return -3;
    }
    // SAFETY: ptr/bytes_len came from cd_alloc(bytes_len) (contract).
    let raw = unsafe { Vec::from_raw_parts(ptr, bytes_len, bytes_len) };
    let (frames, _) = raw.as_chunks::<4>();
    let samples: Vec<f32> = frames
        .iter()
        .map(|c| {
            let v = f32::from_le_bytes(*c);
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        })
        .collect();
    drop(raw);
    let json = decode_json(&samples, sample_rate);
    let n = json.len();
    set_out(json.into_bytes());
    i32::try_from(n).unwrap_or(-3)
}

/// Decode samples and describe the result as JSON (pure function, testable natively).
pub fn decode_json(samples: &[f32], sample_rate: u32) -> String {
    let out = chimedrop_core::decode(samples, sample_rate);
    match out.result {
        Ok(m) => {
            let hex: String = m.iter().map(|b| format!("{b:02x}")).collect();
            format!(
                "{{\"ok\":true,\"hex\":\"{hex}\",\"report\":{}}}",
                out.report.to_json()
            )
        }
        Err(e) => format!(
            "{{\"ok\":false,\"error\":\"{}\",\"hint\":\"{}\",\"report\":{}}}",
            e.code(),
            e.hint(), // fixed ASCII sentences without quotes or backslashes
            out.report.to_json()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_round_trip() {
        let msg = b"kiosk-42";
        let p = cd_alloc(msg.len());
        assert!(!p.is_null());
        // SAFETY: p has msg.len() bytes from cd_alloc.
        unsafe { std::ptr::copy_nonoverlapping(msg.as_ptr(), p, msg.len()) };
        // SAFETY: p came from cd_alloc(msg.len()).
        let n = unsafe { cd_encode(p, msg.len(), 48_000) };
        assert!(n > 0);
        let pcm: Vec<u8> = OUT.with(|o| o.borrow().clone());
        assert_eq!(pcm.len(), n as usize * 4);
        let q = cd_alloc(pcm.len());
        // SAFETY: q has pcm.len() bytes.
        unsafe { std::ptr::copy_nonoverlapping(pcm.as_ptr(), q, pcm.len()) };
        // SAFETY: q came from cd_alloc(n * 4).
        let len = unsafe { cd_decode(q, n as usize, 48_000) };
        assert!(len > 0);
        let json = OUT.with(|o| String::from_utf8(o.borrow().clone()).unwrap());
        assert!(json.contains("\"hex\":\"6b696f736b2d3432\""), "{json}");
    }

    #[test]
    fn tones_start_with_preamble() {
        // SAFETY: null with len 0 is the documented empty-message form.
        let n = unsafe { cd_tones(std::ptr::null_mut(), 0) };
        assert_eq!(n, 4 + 15 + 15);
        let t: Vec<u8> = OUT.with(|o| o.borrow().clone());
        assert_eq!(&t[..4], &[16, 17, 18, 19]);
        assert!(t[4..].iter().all(|&x| x < 16));
    }

    #[test]
    fn rejects_bad_sizes() {
        assert!(cd_alloc(0).is_null());
        assert!(cd_alloc(MAX_ALLOC + 1).is_null());
        // SAFETY: null pointers are rejected before use.
        assert_eq!(unsafe { cd_decode(std::ptr::null_mut(), 10, 48_000) }, -3);
        // SAFETY: as above.
        assert_eq!(
            unsafe { cd_decode(std::ptr::null_mut(), usize::MAX, 48_000) },
            -3
        );
        assert!(cd_encode_empty(48_000) > 0);
        assert_eq!(cd_encode_empty(1), -2);
    }

    #[test]
    fn failure_json_is_well_formed() {
        let j = decode_json(&[0.0; 16_000], 16_000);
        assert!(j.starts_with("{\"ok\":false,\"error\":\"no_signal\""));
        assert!(j.ends_with("}}"));
    }
}
