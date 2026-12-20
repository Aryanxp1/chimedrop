//! ChimeDrop: a short message becomes a soft pentatonic wind chime, and the chime comes back
//! as exactly that message, or as a clear refusal. Never as a wrong message.
//!
//! Signal: one note per 4-bit symbol, picked from 16 notes of the C-major pentatonic scale
//! (C5..C8), after a start signal of C4 E4 G4 A4 and before a closing C5. Notes swell in and
//! ring into each other, so the data sounds like a wind chime, not a modem.
//! Repair: Reed-Solomon RS(15,k) over GF(16), so one wrong note costs exactly one symbol;
//! notes the listener was unsure of are retried as erasures.
//! Check: CRC-32 over length and message must match before anything is returned.
//! Rust standard library only.

use std::f64::consts::PI;
use std::io::{Read, Write};
use std::process::ExitCode;

/// Longest message in bytes: fits any Wi-Fi join string (32-byte name + 63-byte password).
pub const MAX_LEN: usize = 120;
/// Accepted sample rates in Hz (the top note is 4186 Hz).
pub const RATES: std::ops::RangeInclusive<u32> = 16_000..=96_000;
const MAX_WAV_BYTES: usize = 16 << 20;
/// One note every 60 ms: about 17 notes a second, calm enough to sound like a chime.
const SYMBOL_S: f64 = 0.060;
const PREAMBLE: [i32; 4] = [60, 64, 67, 69];
const HEADER_K: usize = 5;
const PAYLOAD_K: usize = 9;
const MARK: [u8; 2] = [0xC, 0x3];

// ---------- GF(16): x^4 + x + 1, generator 2 ----------

/// Powers of alpha (alpha^0..alpha^14) and their discrete logs; tests/ re-derives both from x^4 + x + 1.
const EXP: [u8; 15] = [1, 2, 4, 8, 3, 6, 12, 11, 5, 10, 7, 14, 15, 13, 9];
const LOG: [u8; 16] = [0, 0, 1, 4, 2, 8, 5, 10, 3, 14, 9, 7, 6, 13, 11, 12];

/// Multiply two GF(16) elements.
pub fn mul(a: u8, b: u8) -> u8 {
    let log_sum = LOG[a as usize] + LOG[b as usize];
    [0, pow(log_sum as usize)][usize::from(a != 0 && b != 0)]
}

/// alpha^e.
pub fn pow(e: usize) -> u8 {
    EXP[e % 15]
}

/// Evaluate a polynomial with ascending coefficients at `x`.
pub fn eval(p: &[u8], x: u8) -> u8 {
    p.iter().rev().fold(0, |acc, &c| mul(acc, x) ^ c)
}

/// Product of two polynomials: coefficient k sums a[i] * b[k - i].
fn poly_mul(a: &[u8], b: &[u8]) -> Vec<u8> {
    let term = |k: usize, i: usize| if k >= i && k - i < b.len() { mul(a[i], b[k - i]) } else { 0 };
    (0..a.len() + b.len() - 1).map(|k| (0..a.len()).fold(0, |s, i| s ^ term(k, i))).collect()
}

// ---------- Reed-Solomon RS(15,k): parity at indices 0..p, message at p..15 ----------

/// Systematic encode of `15 - p` symbols with `p` parity symbols (roots alpha^1..alpha^p).
pub fn rs_encode(msg: &[u8], p: usize) -> [u8; 15] {
    let mut word = [0u8; 15];
    word[p..].copy_from_slice(msg);
    // Encoding is decoding with every parity symbol erased: the decoder fills them in.
    rs_decode(&word, p, &(0..p).collect::<Vec<_>>()).map_or(word, |(w, _)| w)
}

/// Errors-and-erasures decode. Returns (corrected word, symbols fixed), or None beyond capacity.
pub fn rs_decode(received: &[u8; 15], p: usize, erasures: &[usize]) -> Option<([u8; 15], usize)> {
    let syndromes = |w: &[u8]| (1..=p).map(|i| eval(w, pow(i))).collect::<Vec<u8>>();
    let (synd, f, inv) = (syndromes(received), erasures.len(), |a: u8| pow(15 - LOG[a as usize] as usize));
    // Berlekamp-Massey, started from the erasure locator.
    let mut lam = erasures.iter().fold(vec![1u8], |l, &e| poly_mul(&l, &[1, pow(e)]));
    let (mut prev, mut len) = (lam.clone(), f);
    for r in f + 1..=p {
        let delta = (0..lam.len().min(r)).fold(0, |d, i| d ^ mul(lam[i], synd[r - 1 - i]));
        prev.insert(0, 0);
        if delta != 0 {
            let at = |v: &[u8], i: usize| v.get(i).copied().unwrap_or(0);
            let next: Vec<u8> =
                (0..lam.len().max(prev.len())).map(|i| at(&lam, i) ^ mul(delta, at(&prev, i))).collect();
            if 2 * len < r + f {
                prev = lam.iter().map(|&c| mul(c, inv(delta))).collect();
                len = r + f - len;
            }
            lam = next;
        }
    }
    let degree = lam.iter().rposition(|&c| c != 0).unwrap_or(0);
    // Chien search, then a capacity check: 2*errors + erasures <= p.
    let pos: Vec<usize> = (0..15).filter(|&j| eval(&lam, pow(15 - j)) == 0).collect();
    let errors = pos.iter().filter(|j| !erasures.contains(j)).count();
    if pos.len() != degree || 2 * errors + f > p {
        return None;
    }
    // Forney: e_j = omega(X^-1) / lambda'(X^-1).
    let omega = &poly_mul(&synd, &lam)[..p];
    let deriv: Vec<u8> = (1..lam.len()).map(|i| if i % 2 == 1 { lam[i] } else { 0 }).collect();
    let mut word = *received;
    for &j in &pos {
        // A zero derivative cannot happen for a true locator; if it does, the syndrome check rejects.
        word[j] ^= mul(eval(omega, pow(15 - j)), inv(eval(&deriv, pow(15 - j))));
    }
    let fixed = (0..15).filter(|&j| word[j] != received[j]).count();
    syndromes(&word).iter().all(|&s| s == 0).then_some((word, fixed))
}

/// Decode with retries: errors only, then erase the 1, 2, ... least confident symbols.
/// Returns (message, symbols fixed, erasures used).
fn rs_retry(word: &[u8; 15], conf: &[f32], p: usize, ok: impl Fn(&[u8]) -> bool) -> Option<(Vec<u8>, usize, usize)> {
    let mut order: Vec<usize> = (0..15).collect();
    order.sort_by(|&a, &b| conf[a].total_cmp(&conf[b]));
    (0..=p).find_map(|f| {
        rs_decode(word, p, &order[..f]).filter(|(w, _)| ok(&w[p..])).map(|(w, n)| (w[p..].to_vec(), n, f))
    })
}

// ---------- Frame: header RS(15,5) + interleaved payload RS(15,9) + CRC-32 ----------

/// CRC-32 (IEEE, reflected): eight shift-and-xor steps per byte.
pub fn crc32(data: &[u8]) -> u32 {
    let step = |c: u32, _| (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
    !data.iter().fold(!0u32, |c, &b| (0..8).fold(c ^ u32::from(b), step))
}

/// Symbols for a message: header codeword, then payload codewords sent column by column.
pub fn frame(msg: &[u8]) -> Vec<u8> {
    let len = msg.len() as u8;
    let mut out = rs_encode(&[1, len >> 4, len & 15, MARK[0], MARK[1]], 15 - HEADER_K).to_vec();
    let bytes = [msg, &crc32(&[&[len], msg].concat()).to_be_bytes()].concat();
    let mut nib: Vec<u8> = bytes.iter().flat_map(|b| [b >> 4, b & 15]).collect();
    nib.resize(nib.len().div_ceil(PAYLOAD_K) * PAYLOAD_K, 0);
    let words: Vec<[u8; 15]> = nib.chunks(PAYLOAD_K).map(|c| rs_encode(c, 15 - PAYLOAD_K)).collect();
    (0..15).for_each(|col| out.extend(words.iter().map(|w| w[col])));
    out
}

// ---------- Modem: pentatonic notes, start-signal sync, Goertzel detection ----------

fn midi_hz(m: i32) -> f64 {
    440.0 * 2f64.powf(f64::from(m - 69) / 12.0)
}

/// Frequency of data symbol `s`: C-major pentatonic from C5 upward.
pub fn note_hz(s: u8) -> f64 {
    let s = i32::from(s);
    midi_hz(72 + 12 * (s / 5) + [0, 2, 4, 7, 9][(s % 5) as usize])
}

fn samples_of(rate: u32, secs: f64) -> usize {
    (f64::from(rate) * secs).round() as usize
}

/// Render the start signal, the data notes and a closing C5 as soft, overlapping bell tones.
/// Each note swells in over 6 ms and fades with a 50 ms time constant while the next note
/// starts, so notes blend like a wind chime. Phase runs on across notes, so a repeated note
/// rings on instead of cancelling, and higher notes play quieter because ears favour them.
pub fn synth(symbols: &[u8], rate: u32) -> Vec<f32> {
    let (n, pad, ring, sr) =
        (samples_of(rate, SYMBOL_S), samples_of(rate, 0.15), samples_of(rate, 0.3), f64::from(rate));
    let pitches = PREAMBLE.iter().map(|&m| midi_hz(m)).chain(symbols.iter().map(|&s| note_hz(s))).chain([midi_hz(72)]);
    // One bell envelope for every note: 6 ms raised-cosine swell, 50 ms decay, 100 ms fade-out.
    let env: Vec<f64> = (0..ring)
        .map(|i| i as f64 / sr)
        .map(|t| (0.5 - 0.5 * (PI * (t / 0.006).min(1.0)).cos()) * (-t / 0.05).exp() * ((0.3 - t) / 0.1).min(1.0))
        .collect();
    let mut out = vec![0.0f32; 2 * pad + (symbols.len() + 5) * n + ring];
    for (k, f) in pitches.enumerate() {
        let (level, start) = (0.3 * (523.25 / f).sqrt().min(1.0), pad + k * n);
        for (i, v) in out[start..start + ring].iter_mut().enumerate() {
            *v += (level * env[i] * (2.0 * PI * f * (i + k * n) as f64 / sr).sin()) as f32;
        }
    }
    out
}

/// Power of `freq` in the window `x` (Goertzel algorithm).
fn power(x: &[f32], freq: f64, rate: u32) -> f64 {
    let k = 2.0 * (2.0 * PI * freq / f64::from(rate)).cos();
    let (s1, s2) = x.iter().fold((0.0, 0.0), |(s1, s2), &v| (f64::from(v) + k * s1 - s2, s1));
    s1 * s1 + s2 * s2 - k * s1 * s2
}

/// Find where the start signal begins: coarse scan, then a fine search around the best hit.
fn sync(x: &[f32], rate: u32) -> Option<usize> {
    let (n, ring) = (samples_of(rate, SYMBOL_S), samples_of(rate, SYMBOL_S - 0.004));
    // Score the whole note slot: misalignment either way lowers it. Compare only the four
    // start pitches with each other, so broadband noise and a small speaker's weak bass cancel out.
    let share = |w: &[f32], i: usize| {
        let p = PREAMBLE.map(|m| power(w, midi_hz(m), rate));
        p[i] / p.iter().sum::<f64>().max(1e-12)
    };
    let note = |s: usize, i: usize| x.get(s + i * n..s + i * n + ring).map(|w| share(w, i));
    let score = |s: usize| (0..4).map(|i| note(s, i).unwrap_or(0.0)).sum::<f64>() / 4.0;
    let last = x.len().checked_sub(4 * n)?;
    let best = |it: &mut dyn Iterator<Item = usize>| it.map(|s| (s, score(s))).max_by(|a, b| a.1.total_cmp(&b.1));
    let (coarse, _) = best(&mut (0..=last).step_by(n / 4))?;
    let fine = best(&mut (coarse.saturating_sub(n / 4)..=(coarse + n / 4).min(last)).step_by((n / 64).max(1)))?;
    (fine.1 >= 0.5).then_some(fine.0)
}

/// Detect `count` data notes after the start signal at `start`, with a confidence for each.
fn demod(x: &[f32], rate: u32, start: usize, count: usize) -> Option<(Vec<u8>, Vec<f32>)> {
    let n = samples_of(rate, SYMBOL_S);
    let (a, b) = (samples_of(rate, 0.008), samples_of(rate, SYMBOL_S - 0.004));
    let (mut out, mut prev) = ((Vec::with_capacity(count), Vec::with_capacity(count)), [0.0; 16]);
    for i in 0..count {
        let w = x.get(start + (4 + i) * n + a..start + (4 + i) * n + b)?;
        let now: [f64; 16] = std::array::from_fn(|s| power(w, note_hz(s as u8), rate));
        // The previous note (and the room) keep ringing: discount 70% of what each pitch had a note ago.
        let mut p: Vec<(f64, u8)> = (0..16).map(|s| (now[s] - 0.7 * prev[s], s as u8)).collect();
        prev = now;
        p.sort_by(|u, v| v.0.total_cmp(&u.0));
        out.0.push(p[0].1);
        out.1.push((1.0 - p[1].0.max(0.0) / p[0].0.max(1e-12)) as f32);
    }
    Some(out)
}

// ---------- The two promises: encode, and decode exactly or not at all ----------

/// Message bytes to PCM samples in [-1, 1].
pub fn encode(msg: &[u8], rate: u32) -> Result<Vec<f32>, &'static str> {
    let ok = msg.len() <= MAX_LEN && RATES.contains(&rate);
    ok.then(|| synth(&frame(msg), rate)).ok_or("The message must be at most 120 bytes (and 16 to 96 kHz).")
}

/// PCM samples to (exact message, report), or a sentence saying why not. The report says what the
/// decoder saw (where the chime starts, how clear the notes were, what was repaired), never the message.
pub fn decode(x: &[f32], rate: u32) -> Result<(Vec<u8>, String), &'static str> {
    RATES.contains(&rate).then_some(()).ok_or("This recording's sample rate is not supported: use 16 to 96 kHz.")?;
    let start = sync(x, rate).ok_or("No chime was found. Play it closer to the microphone.")?;
    let cut = "The chime is cut off. Record the whole chime, from before it starts.";
    let (hs, hc) = demod(x, rate, start, 15).ok_or(cut)?;
    let head_ok = |h: &[u8]| h[0] == 1 && h[3..] == MARK && usize::from(h[1] << 4 | h[2]) <= MAX_LEN;
    let (h, mut fixed, mut erased) = rs_retry(&hs.try_into().map_err(|_| cut)?, &hc, 15 - HEADER_K, head_ok)
        .ok_or("The start of the chime is too damaged to read. Try a quieter spot.")?;
    let len = usize::from(h[1] << 4 | h[2]);
    let c = (2 * (len + 4)).div_ceil(PAYLOAD_K);
    let (syms, conf) = demod(x, rate, start, 15 + 15 * c).ok_or(cut)?;
    // Clarity: how far, on average, the winning pitch stood above the runner-up.
    let clarity = conf.iter().map(|&q| -10.0 * f64::from(1.0 - q).max(1e-6).log10()).sum::<f64>() / conf.len() as f64;
    let mut nib = Vec::with_capacity(c * PAYLOAD_K);
    for row in 0..c {
        let word: [u8; 15] = std::array::from_fn(|col| syms[15 + col * c + row]);
        let cf: Vec<f32> = (0..15).map(|col| conf[15 + col * c + row]).collect();
        let (m, f, e) = rs_retry(&word, &cf, 15 - PAYLOAD_K, |_| true)
            .ok_or("The chime is too damaged to repair, so nothing was returned. Play it again.")?;
        nib.extend(m);
        (fixed, erased) = (fixed + f, erased + e);
    }
    let bytes: Vec<u8> = nib.chunks(2).take(len + 4).map(|p| p[0] << 4 | p[1]).collect();
    let (msg, crc) = bytes.split_at(len);
    if crc != crc32(&[&[len as u8], msg].concat()).to_be_bytes() {
        return Err("The final check failed, so nothing was returned. Play the chime again.");
    }
    let at = start as f64 / f64::from(rate);
    Ok((
        msg.to_vec(),
        format!("start {at:.2} s | clarity {clarity:.0} dB | {fixed} notes repaired ({erased} as erasures)"),
    ))
}

// ---------- WAV files and the damage simulator ----------

/// Mono 16-bit PCM WAV.
pub fn wav_write(x: &[f32], rate: u32) -> Vec<u8> {
    let data = (x.len() * 2) as u32;
    // RIFF header; fmt chunk: 16 bytes, PCM, mono, rate, byte rate, block align 2, 16 bits.
    let mut out = [b"RIFF".as_slice(), &(36 + data).to_le_bytes(), b"WAVEfmt ", &[16, 0, 0, 0, 1, 0, 1, 0]].concat();
    out.extend([rate.to_le_bytes(), (rate * 2).to_le_bytes(), [2, 0, 16, 0], *b"data", data.to_le_bytes()].concat());
    out.extend(x.iter().flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()));
    out
}

/// Read a 16-bit PCM WAV (mono, or stereo mixed to mono). Walks chunks with bounds checks.
pub fn wav_read(b: &[u8]) -> Result<(Vec<f32>, u32), &'static str> {
    let bad = "This is not a 16-bit PCM WAV file.";
    if b.len() > MAX_WAV_BYTES || b.get(0..4) != Some(b"RIFF") || b.get(8..12) != Some(b"WAVE") {
        return Err(if b.len() > MAX_WAV_BYTES { "The file is larger than 16 MB." } else { bad });
    }
    let u16_at = |i: usize| b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]));
    let u32_at = |i: usize| b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    let (mut pos, mut fmt, mut data) = (12usize, None, None);
    while let Some(size) = u32_at(pos + 4).map(|s| s as usize) {
        let body = pos + 8..(pos + 8).saturating_add(size).min(b.len());
        match &b[pos..pos + 4] {
            b"fmt " if body.len() >= 16 => {
                fmt = Some((u16_at(pos + 8), u16_at(pos + 10), u32_at(pos + 12), u16_at(pos + 22)));
            }
            b"data" => data = Some(&b[body.clone()]),
            _ => {}
        }
        pos = body.end + (size & 1);
    }
    let Some((Some(1 | 0xFFFE), Some(ch @ 1..=2), Some(rate), Some(16))) = fmt else { return Err(bad) };
    let frames = data.ok_or(bad)?.chunks_exact(2 * usize::from(ch));
    Ok((frames.map(|f| pcm16(f).sum::<f32>() / f32::from(ch)).collect(), rate))
}

/// Little-endian 16-bit samples as floats in [-1, 1).
fn pcm16(b: &[u8]) -> impl Iterator<Item = f32> + '_ {
    b.chunks_exact(2).map(|s| f32::from(i16::from_le_bytes([s[0], s[1]])) / 32768.0)
}

/// Simulate a bad recording: late start, hard clipping at `clip` x peak, Gaussian noise.
pub fn corrupt(x: &[f32], rate: u32, noise: f64, clip: f64, delay: f64, seed: u64) -> Vec<f32> {
    let mut state = seed;
    let mut uniform = move || {
        state = state.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F); // 64-bit LCG
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs())) * clip.clamp(0.01, 1.0) as f32;
    let clean = std::iter::repeat_n(0.0, samples_of(rate, delay.clamp(0.0, 30.0))).chain(x.iter().copied());
    let gauss = move || (-2.0 * uniform().max(1e-300).ln()).sqrt() * (2.0 * PI * uniform()).cos();
    clean.scan(gauss, |g, v| Some((f64::from(v.clamp(-peak, peak)) + noise * g()).clamp(-1.0, 1.0) as f32)).collect()
}

// ---------- Command line ----------

const USAGE: &str = "ChimeDrop: send a short message as a soft wind chime; get it back exactly, or a clear refusal.
  chimedrop encode <TEXT> <OUT.wav | ->     chimedrop decode <IN.wav>     (- writes the WAV to stdout)
  chimedrop listen <RATE>        decode live raw 16-bit mono PCM from stdin (arecord, sox, ffmpeg)
  chimedrop corrupt <IN.wav> <OUT.wav> [--noise 0.15] [--clip 0.7] [--delay 0.25] [--seed 42]
Up to 120 bytes. Text goes to stdout, the report to stderr. Exit: 0 ok, 1 refused, 2 usage, 3 file.";

/// Print the decoded text on stdout and what the decoder saw on stderr.
fn print_ok((msg, report): (Vec<u8>, String)) -> Result<(), (u8, String)> {
    let text = String::from_utf8(msg).map_err(|_| (1, "refused: the message is not UTF-8 text.".to_string()))?;
    println!("{text}");
    eprintln!("ok: {} bytes | {report} | checksum ok", text.len());
    Ok(())
}

fn run(args: &[&str]) -> Result<(), (u8, String)> {
    let usage = |m: &str| (2, format!("{m}\n\n{USAGE}"));
    let io = |p: &str, e: &dyn std::fmt::Display| (3, format!("{p}: {e}"));
    let read = |p: &str| match std::fs::metadata(p) {
        Ok(m) if m.len() > MAX_WAV_BYTES as u64 => Err(io(p, &"the file is larger than 16 MB.")),
        _ => wav_read(&std::fs::read(p).map_err(|e| io(p, &e))?).map_err(|e| io(p, &e)),
    };
    let write = |p: &str, b: Vec<u8>| match p {
        "-" => std::io::stdout().write_all(&b).map_err(|e| io(p, &e)),
        _ => std::fs::write(p, b).map_err(|e| io(p, &e)),
    };
    match args {
        ["encode", text, out] => {
            let x = encode(text.as_bytes(), 44_100).map_err(|e| (2, e.to_string()))?;
            write(out, wav_write(&x, 44_100))?;
            let secs = x.len() as f64 / 44_100.0;
            eprintln!("wrote {out}: {} bytes as a {secs:.1} s chime. Anyone who hears it can decode it.", text.len());
        }
        ["decode", input] => {
            let (x, rate) = read(input)?;
            print_ok(decode(&x, rate).map_err(|e| (1, format!("refused: {e}")))?)?;
        }
        ["listen", rate] => {
            let rate = rate.parse().ok().filter(|r| RATES.contains(r)).ok_or_else(|| usage("Rate: 16000 to 96000."))?;
            let (mut pcm, mut stdin) = (Vec::new(), std::io::stdin().lock());
            eprintln!("listening at {rate} Hz on stdin; play the chime now");
            loop {
                // Read one second at a time and keep the last 30 seconds.
                let (mut chunk, second) = (Vec::new(), u64::from(rate) * 2);
                let got = (&mut stdin).take(second).read_to_end(&mut chunk).map_err(|e| io("stdin", &e))?;
                pcm.extend(pcm16(&chunk));
                pcm.drain(..pcm.len().saturating_sub(rate as usize * 30));
                match decode(&pcm, rate) {
                    Ok(found) => return print_ok(found),
                    Err(e) if got == 0 => return Err((1, format!("refused: {e}"))),
                    Err(_) => {}
                }
            }
        }
        ["corrupt", input, out, opts @ ..] => {
            let mut o = [("--noise", 0.15), ("--clip", 0.7), ("--delay", 0.25), ("--seed", 42.0)];
            for pair in opts.chunks(2) {
                let value = pair.get(1).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v >= 0.0);
                let slot = o.iter_mut().find(|s| s.0 == pair[0]).ok_or_else(|| usage("Unknown corrupt option."))?;
                slot.1 = value.ok_or_else(|| usage(&format!("{} needs a number of 0 or more.", pair[0])))?;
            }
            let (x, rate) = read(input)?;
            write(out, wav_write(&corrupt(&x, rate, o[0].1, o[1].1, o[2].1, o[3].1 as u64), rate))?;
            eprintln!("wrote {out}: noise {}, clip {} x peak, {} s late, seed {}", o[0].1, o[1].1, o[2].1, o[3].1);
        }
        ["--help" | "-h" | "help"] => println!("{USAGE}"),
        _ => return Err(usage("Unknown or incomplete command.")),
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Err((code, msg)) = run(&args.iter().map(String::as_str).collect::<Vec<_>>()) else { return ExitCode::SUCCESS };
    eprintln!("{msg}");
    ExitCode::from(code)
}
