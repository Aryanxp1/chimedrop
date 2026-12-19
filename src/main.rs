//! ChimeDrop: a short message becomes a pentatonic wind chime, and the chime comes back as
//! exactly that message, or as a clear failure. Never as a wrong message.
//!
//! Signal: one tone per 4-bit symbol, picked from 16 notes of the C-major pentatonic scale
//! (C5..C8), after a start signal of C4 E4 G4 A4. Repair: Reed-Solomon RS(15,k) over GF(16),
//! so one wrong note costs exactly one symbol; low-confidence notes are retried as erasures.
//! Check: CRC-32 over length and message must match before anything is returned.
//! Rust standard library only.

use std::f64::consts::PI;
use std::process::ExitCode;

/// Longest message in bytes.
pub const MAX_LEN: usize = 200;
/// Accepted sample rates in Hz (the top note is 4186 Hz).
pub const RATES: std::ops::RangeInclusive<u32> = 16_000..=96_000;
const MAX_WAV_BYTES: usize = 16 << 20;
const SYMBOL_S: f64 = 0.040;
const PAD_S: f64 = 0.15;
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

fn inv(a: u8) -> u8 {
    pow(15 - LOG[a as usize] as usize)
}

/// Evaluate a polynomial with ascending coefficients at `x`.
pub fn eval(p: &[u8], x: u8) -> u8 {
    p.iter().rev().fold(0, |acc, &c| mul(acc, x) ^ c)
}

fn poly_mul(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = vec![0; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            out[i + j] ^= mul(x, y);
        }
    }
    out
}

// ---------- Reed-Solomon RS(15,k): parity at indices 0..p, message at p..15 ----------

/// Systematic encode of `15 - p` symbols with `p` parity symbols (roots alpha^1..alpha^p).
pub fn rs_encode(msg: &[u8], p: usize) -> [u8; 15] {
    let gen = (1..=p).fold(vec![1u8], |g, i| poly_mul(&g, &[pow(i), 1]));
    let mut word = [0u8; 15];
    word[p..].copy_from_slice(msg);
    // Long division of msg(x) * x^p by the generator; the remainder is the parity.
    let rem = (p..15).rev().fold(word, |mut r, deg| {
        let c = r[deg];
        gen.iter().enumerate().for_each(|(i, &g)| r[deg - p + i] ^= mul(c, g));
        r
    });
    word[..p].copy_from_slice(&rem[..p]);
    word
}

fn syndromes(w: &[u8], p: usize) -> Vec<u8> {
    (1..=p).map(|i| eval(w, pow(i))).collect()
}

/// Errors-and-erasures decode. Returns (message, symbols fixed), or None beyond capacity.
pub fn rs_decode(received: &[u8; 15], p: usize, erasures: &[usize]) -> Option<(Vec<u8>, usize)> {
    let (synd, f) = (syndromes(received, p), erasures.len());
    // Berlekamp-Massey, started from the erasure locator.
    let mut lam = erasures.iter().fold(vec![1u8], |l, &e| poly_mul(&l, &[1, pow(e)]));
    let (mut prev, mut len) = (lam.clone(), f);
    for r in f + 1..=p {
        let delta = (0..lam.len().min(r)).fold(0, |d, i| d ^ mul(lam[i], synd[r - 1 - i]));
        prev.insert(0, 0);
        if delta != 0 {
            let mut next = lam.clone();
            next.resize(next.len().max(prev.len()), 0);
            prev.iter().enumerate().for_each(|(i, &b)| next[i] ^= mul(delta, b));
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
    let mut omega = poly_mul(&synd, &lam);
    omega.truncate(p);
    let deriv: Vec<u8> = (1..lam.len()).map(|i| if i % 2 == 1 { lam[i] } else { 0 }).collect();
    let mut word = *received;
    for &j in &pos {
        // A zero derivative cannot happen for a true locator; if it does, the syndrome check rejects.
        word[j] ^= mul(eval(&omega, pow(15 - j)), inv(eval(&deriv, pow(15 - j))));
    }
    let fixed = (0..15).filter(|&j| word[j] != received[j]).count();
    syndromes(&word, p).iter().all(|&s| s == 0).then(|| (word[p..].to_vec(), fixed))
}

/// Decode with retries: errors only, then erase the 1, 2, ... least confident symbols.
fn rs_retry(word: &[u8; 15], conf: &[f32], p: usize, ok: impl Fn(&[u8]) -> bool) -> Option<(Vec<u8>, usize)> {
    let mut order: Vec<usize> = (0..15).collect();
    order.sort_by(|&a, &b| conf[a].total_cmp(&conf[b]));
    (0..=p).filter_map(|f| rs_decode(word, p, &order[..f])).find(|(m, _)| ok(m))
}

// ---------- Frame: header RS(15,5) + interleaved payload RS(15,9) + CRC-32 ----------

/// CRC-32 (IEEE).
pub fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |mut c, &b| {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
        c
    })
}

fn blocks(len: usize) -> usize {
    (2 * (len + 4)).div_ceil(PAYLOAD_K)
}

/// Symbols for a message: header codeword, then payload codewords sent column by column.
pub fn frame(msg: &[u8]) -> Vec<u8> {
    let len = msg.len() as u8;
    let mut out = rs_encode(&[1, len >> 4, len & 15, MARK[0], MARK[1]], 15 - HEADER_K).to_vec();
    let bytes = [msg, &crc32(&[&[len], msg].concat()).to_be_bytes()].concat();
    let mut nib: Vec<u8> = bytes.iter().flat_map(|b| [b >> 4, b & 15]).collect();
    nib.resize(blocks(msg.len()) * PAYLOAD_K, 0);
    let words: Vec<[u8; 15]> = nib.chunks(PAYLOAD_K).map(|c| rs_encode(c, 15 - PAYLOAD_K)).collect();
    (0..15).for_each(|col| out.extend(words.iter().map(|w| w[col])));
    out
}

// ---------- Modem: pentatonic tones, start-signal sync, Goertzel detection ----------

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

/// Render the start signal and `symbols` as a chime: soft attack, bell decay, short gap.
pub fn synth(symbols: &[u8], rate: u32) -> Vec<f32> {
    let (n, pad, sr) = (samples_of(rate, SYMBOL_S), samples_of(rate, PAD_S), f64::from(rate));
    let ring = samples_of(rate, SYMBOL_S - 0.004);
    let freqs = PREAMBLE.iter().map(|&m| midi_hz(m)).chain(symbols.iter().map(|&s| note_hz(s)));
    let mut out = vec![0.0f32; pad];
    for f in freqs {
        out.extend((0..n).map(|i| {
            let t = i as f64 / sr;
            let edge = (t / 0.002).min(1.0).min((ring as f64 - i as f64) / (0.003 * sr)).max(0.0);
            (0.8 * edge * (-t / 0.045).exp() * (2.0 * PI * f * t).sin()) as f32
        }));
    }
    out.resize(out.len() + pad, 0.0);
    out
}

/// Share of the window's energy at `freq` (Goertzel), about 1.0 for a clean tone.
fn tone_share(x: &[f32], freq: f64, rate: u32) -> f64 {
    let k = 2.0 * (2.0 * PI * freq / f64::from(rate)).cos();
    let (s1, s2) = x.iter().fold((0.0, 0.0), |(s1, s2), &v| (f64::from(v) + k * s1 - s2, s1));
    let energy: f64 = x.iter().map(|&v| f64::from(v).powi(2)).sum();
    (s1 * s1 + s2 * s2 - k * s1 * s2) / (x.len() as f64 / 2.0 * energy).max(1e-12)
}

/// Find where the start signal begins: coarse scan, then a fine search around the best hit.
fn sync(x: &[f32], rate: u32) -> Option<usize> {
    let (n, ring) = (samples_of(rate, SYMBOL_S), samples_of(rate, SYMBOL_S - 0.004));
    // Score the whole ringing part of each start note: misalignment either way lowers it.
    let note =
        |s: usize, i: usize| x.get(s + i * n..s + i * n + ring).map(|w| tone_share(w, midi_hz(PREAMBLE[i]), rate));
    let score = |s: usize| (0..4).map(|i| note(s, i).unwrap_or(0.0)).sum::<f64>() / 4.0;
    let last = x.len().checked_sub(4 * n)?;
    let best = |it: &mut dyn Iterator<Item = usize>| it.map(|s| (s, score(s))).max_by(|a, b| a.1.total_cmp(&b.1));
    let (coarse, _) = best(&mut (0..=last).step_by(n / 8))?;
    let fine = best(&mut (coarse.saturating_sub(n / 8)..=(coarse + n / 8).min(last)).step_by((n / 64).max(1)))?;
    (fine.1 >= 0.35).then_some(fine.0)
}

/// Detect `count` data symbols after the start signal at `start`, with a confidence for each.
fn demod(x: &[f32], rate: u32, start: usize, count: usize) -> Option<(Vec<u8>, Vec<f32>)> {
    let n = samples_of(rate, SYMBOL_S);
    let (a, b) = (samples_of(rate, 0.003), samples_of(rate, 0.032));
    let mut out = (Vec::with_capacity(count), Vec::with_capacity(count));
    for i in 0..count {
        let w = x.get(start + (4 + i) * n + a..start + (4 + i) * n + b)?;
        let mut p: Vec<(f64, u8)> = (0..16).map(|s| (tone_share(w, note_hz(s), rate), s)).collect();
        p.sort_by(|u, v| v.0.total_cmp(&u.0));
        out.0.push(p[0].1);
        out.1.push((1.0 - p[1].0 / p[0].0.max(1e-12)) as f32);
    }
    Some(out)
}

// ---------- The two promises: encode, and decode exactly or not at all ----------

/// Message bytes to PCM samples in [-1, 1].
pub fn encode(msg: &[u8], rate: u32) -> Result<Vec<f32>, &'static str> {
    if msg.len() > MAX_LEN {
        return Err("The message is longer than 200 bytes. Shorten it.");
    }
    if !RATES.contains(&rate) {
        return Err("The sample rate must be between 16 and 96 kHz.");
    }
    Ok(synth(&frame(msg), rate))
}

/// PCM samples to (exact message, notes repaired), or a sentence saying why not.
pub fn decode(x: &[f32], rate: u32) -> Result<(Vec<u8>, usize), &'static str> {
    if !RATES.contains(&rate) {
        return Err("This recording's sample rate is not supported. Use 16 to 96 kHz.");
    }
    let start = sync(x, rate).ok_or("No chime was found. Play it closer to the microphone.")?;
    let cut = "The chime is cut off. Record the whole chime, from before it starts.";
    let (hs, hc) = demod(x, rate, start, 15).ok_or(cut)?;
    let head_ok = |h: &[u8]| h[0] == 1 && h[3..] == MARK && usize::from(h[1] << 4 | h[2]) <= MAX_LEN;
    let (h, mut fixed) = rs_retry(&hs.try_into().map_err(|_| cut)?, &hc, 15 - HEADER_K, head_ok)
        .ok_or("The start of the chime is too damaged to read. Try a quieter spot.")?;
    let len = usize::from(h[1] << 4 | h[2]);
    let c = blocks(len);
    let (syms, conf) = demod(x, rate, start, 15 + 15 * c).ok_or(cut)?;
    let mut nib = Vec::with_capacity(c * PAYLOAD_K);
    for row in 0..c {
        let word: [u8; 15] = std::array::from_fn(|col| syms[15 + col * c + row]);
        let cf: Vec<f32> = (0..15).map(|col| conf[15 + col * c + row]).collect();
        let (m, f) = rs_retry(&word, &cf, 15 - PAYLOAD_K, |_| true)
            .ok_or("The chime is too damaged to repair, so nothing was returned. Play it again.")?;
        nib.extend(m);
        fixed += f;
    }
    let bytes: Vec<u8> = nib.chunks(2).take(len + 4).map(|p| p[0] << 4 | p[1]).collect();
    let (msg, crc) = bytes.split_at(len);
    if crc != crc32(&[&[len as u8], msg].concat()).to_be_bytes() {
        return Err("The final check failed, so nothing was returned. Play the chime again.");
    }
    Ok((msg.to_vec(), fixed))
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
            b"fmt " => fmt = Some((u16_at(pos + 8), u16_at(pos + 10), u32_at(pos + 12), u16_at(pos + 22))),
            b"data" => data = Some(&b[body.clone()]),
            _ => {}
        }
        pos = body.end + (size & 1);
    }
    let Some((Some(1 | 0xFFFE), Some(ch @ 1..=2), Some(rate), Some(16))) = fmt else { return Err(bad) };
    let sample = |s: &[u8]| f32::from(i16::from_le_bytes([s[0], s[1]])) / 32768.0 / f32::from(ch);
    let frames = data.ok_or(bad)?.chunks_exact(2 * usize::from(ch));
    Ok((frames.map(|f| f.chunks(2).map(sample).sum()).collect(), rate))
}

/// Simulate a bad recording: late start, hard clipping at `clip` x peak, Gaussian noise.
pub fn corrupt(x: &[f32], rate: u32, noise: f64, clip: f64, delay: f64, seed: u64) -> Vec<f32> {
    let mut state = seed;
    let mut uniform = move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs())) * clip.clamp(0.01, 1.0) as f32;
    let late = vec![0.0; samples_of(rate, delay.clamp(0.0, 30.0))];
    let clean = late.iter().chain(x).map(|v| v.clamp(-peak, peak));
    let gauss = move || (-2.0 * uniform().max(1e-300).ln()).sqrt() * (2.0 * PI * uniform()).cos();
    clean.scan(gauss, |g, v| Some((f64::from(v) + noise * g()).clamp(-1.0, 1.0) as f32)).collect()
}

// ---------- Command line ----------

const USAGE: &str = "ChimeDrop: send a short message as a wind chime; get it back exactly, or a clear failure.

  chimedrop encode <TEXT> <OUT.wav>
  chimedrop corrupt <IN.wav> <OUT.wav> [--noise 0.15] [--clip 0.7] [--delay 0.25] [--seed 42]
  chimedrop decode <IN.wav>

Messages are up to 200 bytes of UTF-8. Decode prints the text on stdout and a report on stderr.
Exit codes: 0 ok, 1 decode refused (never a wrong answer), 2 usage, 3 file problem.";

fn run(args: &[&str]) -> Result<(), (u8, String)> {
    let usage = |m: &str| (2, format!("{m}\n\n{USAGE}"));
    let io = |p: &str, e: &dyn std::fmt::Display| (3, format!("{p}: {e}"));
    let read = |p: &str| match std::fs::metadata(p) {
        Ok(m) if m.len() > MAX_WAV_BYTES as u64 => Err(io(p, &"the file is larger than 16 MB.")),
        _ => wav_read(&std::fs::read(p).map_err(|e| io(p, &e))?).map_err(|e| io(p, &e)),
    };
    let write = |p: &str, x: &[f32], rate| std::fs::write(p, wav_write(x, rate)).map_err(|e| io(p, &e));
    match args {
        ["encode", text, out] => {
            let x = encode(text.as_bytes(), 44_100).map_err(|e| (2, e.to_string()))?;
            write(out, &x, 44_100)?;
            eprintln!("wrote {out}: {} bytes as a {:.1} s chime", text.len(), x.len() as f64 / 44_100.0);
        }
        ["corrupt", input, out, opts @ ..] => {
            let mut o = [("--noise", 0.15), ("--clip", 0.7), ("--delay", 0.25), ("--seed", 42.0)];
            for pair in opts.chunks(2) {
                let value = pair.get(1).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v >= 0.0);
                let slot = o.iter_mut().find(|s| s.0 == pair[0]).ok_or_else(|| usage("Unknown corrupt option."))?;
                slot.1 = value.ok_or_else(|| usage(&format!("{} needs a number of 0 or more.", pair[0])))?;
            }
            let (x, rate) = read(input)?;
            write(out, &corrupt(&x, rate, o[0].1, o[1].1, o[2].1, o[3].1 as u64), rate)?;
            eprintln!("wrote {out}: noise {}, clip {} x peak, {} s late, seed {}", o[0].1, o[1].1, o[2].1, o[3].1);
        }
        ["decode", input] => {
            let (x, rate) = read(input)?;
            let (msg, fixed) = decode(&x, rate).map_err(|e| (1, format!("refused: {e}")))?;
            let text = String::from_utf8(msg).map_err(|_| (1, "refused: the message is not UTF-8 text.".into()))?;
            println!("{text}");
            eprintln!("ok: {} bytes, {fixed} notes repaired, checksum verified", text.len());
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
