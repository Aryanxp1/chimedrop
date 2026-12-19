//! `chimedrop` command line. Results on stdout, diagnostics on stderr.
//!
//! Exit codes: 0 ok, 1 clean decode failure, 2 bad usage, 3 I/O error, 4 input over a limit.

mod args;
mod bench;
mod json;
mod serve;

use args::Args;
use chimedrop_core::channel::{apply, Damage};
use chimedrop_core::limits::{MAX_MESSAGE_BYTES, MAX_WAV_BYTES};
use chimedrop_core::{decode, duration_seconds, encode, wav, DecodeError, EncodeError};
use std::io::{Read, Write};
use std::process::ExitCode;

const USAGE: &str = "\
chimedrop: turn a short message into a chime and back, exactly or not at all.

USAGE:
  chimedrop encode <TEXT|-> [-o chime.wav] [--rate 44100]
  chimedrop decode <FILE.wav> [--json]
  chimedrop corrupt <IN.wav> [-o noisy.wav] [--offset-ms 700] [--gain 0.4] [--clip 0.5]
                    [--snr 6] [--dropouts 0] [--dropout-ms 40] [--hum 0] [--seed 42]
  chimedrop bench [--trials 300] [--seed 7] [--json] [--fail-on-wrong]
  chimedrop demo
  chimedrop serve [--addr 127.0.0.1:8787]
  chimedrop --version

Text '-' reads the message from stdin. Messages are at most 200 bytes of UTF-8.
Set CHIMEDROP_LOG=debug to print the decode report on stderr.
Exit codes: 0 ok, 1 clean decode failure, 2 bad usage, 3 I/O error, 4 over a limit.";

enum Fail {
    Usage(String),
    Io(String),
    Limit(String),
    Decode,
}

impl Fail {
    fn code(&self) -> u8 {
        match self {
            Fail::Decode => 1,
            Fail::Usage(_) => 2,
            Fail::Io(_) => 3,
            Fail::Limit(_) => 4,
        }
    }
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let result = match raw.first().map(String::as_str) {
        Some("encode") => cmd_encode(&raw[1..]),
        Some("decode") => cmd_decode(&raw[1..]),
        Some("corrupt") => cmd_corrupt(&raw[1..]),
        Some("bench") => cmd_bench(&raw[1..]),
        Some("demo") => cmd_demo(),
        Some("serve") => cmd_serve(&raw[1..]),
        Some("--version" | "-V") => {
            println!("chimedrop {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--help" | "-h" | "help") => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(Fail::Usage("missing or unknown command".into())),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(f) => {
            match &f {
                Fail::Usage(m) => eprintln!("error: {m}\n\n{USAGE}"),
                Fail::Io(m) | Fail::Limit(m) => eprintln!("error: {m}"),
                Fail::Decode => {}
            }
            ExitCode::from(f.code())
        }
    }
}

fn debug_enabled() -> bool {
    std::env::var("CHIMEDROP_LOG").is_ok_and(|v| v.eq_ignore_ascii_case("debug"))
}

fn read_wav(path: &str) -> Result<wav::Audio, Fail> {
    let meta = std::fs::metadata(path).map_err(|e| Fail::Io(format!("{path}: {e}")))?;
    if meta.len() > MAX_WAV_BYTES as u64 {
        return Err(Fail::Limit(format!(
            "{path} is larger than {} MiB",
            MAX_WAV_BYTES >> 20
        )));
    }
    let bytes = std::fs::read(path).map_err(|e| Fail::Io(format!("{path}: {e}")))?;
    wav::read(&bytes).map_err(|e| match e {
        wav::WavError::TooLarge => Fail::Limit(format!("{path} is too large")),
        wav::WavError::SampleRate => {
            Fail::Limit(format!("{path}: sample rate must be 16 to 96 kHz"))
        }
        other => Fail::Io(format!("{path}: not a readable WAV file ({other:?})")),
    })
}

fn write_file(path: &str, bytes: &[u8]) -> Result<(), Fail> {
    std::fs::write(path, bytes).map_err(|e| Fail::Io(format!("{path}: {e}")))
}

fn message_from(arg: &str) -> Result<Vec<u8>, Fail> {
    if arg != "-" {
        return Ok(arg.as_bytes().to_vec());
    }
    let mut buf = Vec::new();
    std::io::stdin()
        .take(MAX_MESSAGE_BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|e| Fail::Io(format!("stdin: {e}")))?;
    while buf.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
        buf.pop();
    }
    Ok(buf)
}

fn cmd_encode(raw: &[String]) -> Result<(), Fail> {
    let a = Args::parse(raw, &[]).map_err(Fail::Usage)?;
    a.only(&["out", "rate"]).map_err(Fail::Usage)?;
    let text = a
        .positional
        .first()
        .ok_or_else(|| Fail::Usage("encode needs a message".into()))?;
    // Accept the explainer's form too: `encode TEXT out.wav`.
    let out = a
        .get("out")
        .or(a.positional.get(1).map(String::as_str))
        .unwrap_or("chime.wav");
    let rate: u32 = a.num("rate", 44_100).map_err(Fail::Usage)?;
    let msg = message_from(text)?;
    let pcm = encode(&msg, rate).map_err(|e| match e {
        EncodeError::TooLong => Fail::Limit(format!("{e} (got {} bytes)", msg.len())),
        EncodeError::SampleRate => Fail::Limit(e.to_string()),
    })?;
    write_file(out, &wav::write(&pcm, rate))?;
    eprintln!(
        "wrote {out}: {} bytes in a {:.1} s chime at {rate} Hz",
        msg.len(),
        duration_seconds(msg.len())
    );
    Ok(())
}

fn cmd_decode(raw: &[String]) -> Result<(), Fail> {
    let a = Args::parse(raw, &["json"]).map_err(Fail::Usage)?;
    a.only(&["json"]).map_err(Fail::Usage)?;
    let path = a
        .positional
        .first()
        .ok_or_else(|| Fail::Usage("decode needs a WAV file".into()))?;
    let audio = read_wav(path)?;
    let out = decode(&audio.samples, audio.sample_rate);
    if debug_enabled() {
        eprintln!("debug: report {}", out.report.to_json());
    }
    let json = a.has("json");
    match &out.result {
        Ok(msg) => {
            let text = std::str::from_utf8(msg).ok();
            if json {
                println!(
                    "{{\"ok\":true,\"text\":{},\"hex\":\"{}\",\"report\":{}}}",
                    text.map_or("null".to_string(), json::string),
                    json::hex(msg),
                    out.report.to_json()
                );
                return Ok(());
            }
            let Some(text) = text else {
                eprintln!(
                    "error: decoded {} bytes that are not UTF-8 text; use --json for hex",
                    msg.len()
                );
                return Err(Fail::Decode);
            };
            println!("{text}");
            eprintln!(
                "ok: {} bytes, {} tones repaired, checksum verified",
                msg.len(),
                out.report.symbols_corrected
            );
            Ok(())
        }
        Err(e) => {
            if json {
                println!(
                    "{{\"ok\":false,\"error\":\"{}\",\"hint\":{},\"report\":{}}}",
                    e.code(),
                    json::string(e.hint()),
                    out.report.to_json()
                );
            } else {
                eprintln!("failed ({}): {}", e.code(), e.hint());
                if let DecodeError::PayloadUnrecoverable { failed, total } = e {
                    eprintln!(
                        "{failed} of {total} blocks were beyond repair; nothing was returned"
                    );
                }
            }
            Err(Fail::Decode)
        }
    }
}

fn cmd_corrupt(raw: &[String]) -> Result<(), Fail> {
    let a = Args::parse(raw, &[]).map_err(Fail::Usage)?;
    let flags = [
        "out",
        "offset-ms",
        "gain",
        "clip",
        "snr",
        "dropouts",
        "dropout-ms",
        "hum",
        "seed",
    ];
    a.only(&flags).map_err(Fail::Usage)?;
    let input = a
        .positional
        .first()
        .ok_or_else(|| Fail::Usage("corrupt needs a WAV file".into()))?;
    let out = a
        .get("out")
        .or(a.positional.get(1).map(String::as_str))
        .unwrap_or("noisy.wav");
    let u = |e| Fail::Usage(e);
    let offset: f64 = a.num("offset-ms", 700.0).map_err(u)?;
    let gain: f64 = a.num("gain", 0.4).map_err(u)?;
    let clip: f64 = a.num("clip", 0.5).map_err(u)?;
    let snr: f64 = a.num("snr", 6.0).map_err(u)?;
    let drops: usize = a.num("dropouts", 0).map_err(u)?;
    let drop_ms: f64 = a.num("dropout-ms", 40.0).map_err(u)?;
    let hum: f64 = a.num("hum", 0.0).map_err(u)?;
    let seed: u64 = a.num("seed", 42).map_err(u)?;
    if !(0.0..=60_000.0).contains(&offset) || !(0.0..=10.0).contains(&gain) || drops > 50 {
        return Err(Fail::Usage("damage settings out of range".into()));
    }
    let audio = read_wav(input)?;
    let mut damage = vec![
        Damage::Offset(offset / 1000.0),
        Damage::Gain(gain),
        Damage::Clip(clip),
        Damage::Dropouts(drops, drop_ms / 1000.0),
    ];
    if hum > 0.0 {
        damage.push(Damage::Hum(hum));
    }
    damage.push(Damage::Noise(snr));
    let noisy = apply(&audio.samples, audio.sample_rate, &damage, seed);
    write_file(out, &wav::write(&noisy, audio.sample_rate))?;
    eprintln!(
        "wrote {out}: +{offset:.0} ms late start, gain {gain}, clipped at {:.0}% of peak, \
         {snr} dB SNR, {drops} dropouts, seed {seed}",
        clip * 100.0
    );
    Ok(())
}

fn cmd_bench(raw: &[String]) -> Result<(), Fail> {
    let a = Args::parse(raw, &["json", "fail-on-wrong"]).map_err(Fail::Usage)?;
    a.only(&["trials", "seed", "json", "fail-on-wrong"])
        .map_err(Fail::Usage)?;
    let trials: u64 = a.num("trials", 300).map_err(Fail::Usage)?;
    let seed: u64 = a.num("seed", 7).map_err(Fail::Usage)?;
    if trials == 0 || trials > 1_000_000 {
        return Err(Fail::Usage("--trials must be 1..=1000000".into()));
    }
    let per = trials.div_ceil(bench::LEVELS.len() as u64);
    let s = bench::run(per, seed);
    let mut stdout = std::io::stdout().lock();
    if a.has("json") {
        let levels: Vec<String> = s
            .per_level
            .iter()
            .map(|(l, t)| {
                format!(
                    "{{\"level\":\"{}\",\"trials\":{},\"exact\":{},\"clean_fail\":{},\"wrong\":{}}}",
                    l.name(),
                    t.trials,
                    t.exact,
                    t.clean_fail,
                    t.wrong
                )
            })
            .collect();
        let _ = writeln!(
            stdout,
            "{{\"seed\":{seed},\"trials\":{},\"wrong\":{},\"seconds\":{:.2},\"audio_seconds\":{:.1},\"levels\":[{}]}}",
            s.trials(),
            s.wrong(),
            s.seconds,
            s.audio_seconds,
            levels.join(",")
        );
    } else {
        let _ = writeln!(stdout, "chimedrop bench  seed={seed}  trials/level={per}\n");
        let _ = writeln!(
            stdout,
            "{:<11} {:>6} {:>6} {:>10} {:>6} {:>8}  damage",
            "level", "trials", "exact", "clean fail", "WRONG", "exact %"
        );
        for (l, t) in &s.per_level {
            let pct = 100.0 * t.exact as f64 / t.trials.max(1) as f64;
            let _ = writeln!(
                stdout,
                "{:<11} {:>6} {:>6} {:>10} {:>6} {:>7.1}%  {}",
                l.name(),
                t.trials,
                t.exact,
                t.clean_fail,
                t.wrong,
                pct,
                l.describe()
            );
        }
        let _ = writeln!(
            stdout,
            "\nwrong answers: {} of {} trials   ({:.0} s of audio decoded in {:.1} s, {:.0}x real time)",
            s.wrong(),
            s.trials(),
            s.audio_seconds,
            s.seconds,
            s.audio_seconds / s.seconds.max(1e-9)
        );
    }
    if a.has("fail-on-wrong") && s.wrong() > 0 {
        return Err(Fail::Limit(format!("{} wrong answers", s.wrong())));
    }
    Ok(())
}

fn cmd_demo() -> Result<(), Fail> {
    let msg = "WIFI:S:Office;P:S3cr3t;;";
    let rate = 44_100;
    println!("1. encode  \"{msg}\"  -> demo-clean.wav");
    let pcm = encode(msg.as_bytes(), rate).map_err(|e| Fail::Limit(e.to_string()))?;
    write_file("demo-clean.wav", &wav::write(&pcm, rate))?;
    println!(
        "   {:.1} s chime, {} bytes",
        duration_seconds(msg.len()),
        msg.len()
    );
    let damage = [
        Damage::Offset(0.7),
        Damage::Gain(0.4),
        Damage::Clip(0.5),
        Damage::Dropouts(1, 0.04),
        Damage::Noise(6.0),
    ];
    let noisy = apply(&pcm, rate, &damage, 42);
    write_file("demo-noisy.wav", &wav::write(&noisy, rate))?;
    println!("2. corrupt -> demo-noisy.wav  (700 ms late, gain 0.4, clipped at 50%, 40 ms dropout, 6 dB SNR)");
    let audio = wav::read(&wav::write(&noisy, rate)).map_err(|e| Fail::Io(format!("{e:?}")))?;
    let out = decode(&audio.samples, audio.sample_rate);
    match out.result {
        Ok(m) => {
            println!("3. decode  -> \"{}\"", String::from_utf8_lossy(&m));
            println!(
                "   exact: {}   tones repaired: {}   preamble found at {:.0} ms",
                m == msg.as_bytes(),
                out.report.symbols_corrected,
                out.report.sync_offset_ms
            );
            Ok(())
        }
        Err(e) => {
            println!("3. decode  -> clean failure: {}", e.hint());
            Err(Fail::Decode)
        }
    }
}

fn cmd_serve(raw: &[String]) -> Result<(), Fail> {
    let a = Args::parse(raw, &[]).map_err(Fail::Usage)?;
    a.only(&["addr"]).map_err(Fail::Usage)?;
    let addr = a.get("addr").unwrap_or("127.0.0.1:8787");
    let (local, _metrics) =
        serve::start(addr).map_err(|e| Fail::Io(format!("cannot listen on {addr}: {e}")))?;
    if !local.ip().is_loopback() {
        eprintln!("warning: listening on {local}, reachable from other machines");
    }
    eprintln!(
        "ChimeDrop UI at http://{local}/  ({} workers, health at /healthz, metrics at /metrics; Ctrl+C to stop)",
        serve::WORKERS
    );
    loop {
        std::thread::park();
    }
}
