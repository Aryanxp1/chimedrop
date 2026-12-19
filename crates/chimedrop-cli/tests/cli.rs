//! CLI contract: exit codes, stdout/stderr split, JSON keys.
#![allow(clippy::unwrap_used)]

use std::process::{Command, Output};

fn run(args: &[&str], dir: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_chimedrop"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn tmpdir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("chimedrop-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn encode_corrupt_decode_round_trip() {
    let d = tmpdir("rt");
    let o = run(&["encode", "WIFI:S:Office;P:S3cr3t;;", "out.wav"], &d);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let o = run(&["corrupt", "out.wav", "noisy.wav"], &d);
    assert!(o.status.success());
    let o = run(&["decode", "noisy.wav"], &d);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(o.stdout).unwrap(),
        "WIFI:S:Office;P:S3cr3t;;\n"
    );
}

#[test]
fn json_output_has_stable_keys_and_no_secret_in_report() {
    let d = tmpdir("json");
    run(&["encode", "secret-pin-8812", "-o", "a.wav"], &d);
    let o = run(&["decode", "a.wav", "--json"], &d);
    let s = String::from_utf8(o.stdout).unwrap();
    for key in [
        "\"ok\":true",
        "\"text\":\"secret-pin-8812\"",
        "\"report\":{",
        "\"outcome\":\"ok\"",
        "\"timings_us\"",
    ] {
        assert!(s.contains(key), "missing {key} in {s}");
    }
    let report = &s[s.find("\"report\"").unwrap()..];
    assert!(!report.contains("8812"));
}

#[test]
fn exit_codes() {
    let d = tmpdir("codes");
    assert_eq!(run(&[], &d).status.code(), Some(2));
    assert_eq!(run(&["encode"], &d).status.code(), Some(2));
    assert_eq!(run(&["bench", "--trails", "5"], &d).status.code(), Some(2));
    assert_eq!(run(&["decode", "missing.wav"], &d).status.code(), Some(3));
    let long = "x".repeat(201);
    assert_eq!(run(&["encode", &long], &d).status.code(), Some(4));
    std::fs::write(d.join("junk.wav"), b"RIFF....WAVEjunk").unwrap();
    assert_eq!(run(&["decode", "junk.wav"], &d).status.code(), Some(3));
    // Silence is a valid WAV with no chime: clean failure, exit 1, nothing on stdout.
    run(&["encode", "x", "-o", "x.wav"], &d);
    run(
        &[
            "corrupt", "x.wav", "-o", "dead.wav", "--gain", "0", "--snr", "-40",
        ],
        &d,
    );
    let o = run(&["decode", "dead.wav"], &d);
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty());
}

#[test]
fn bench_reports_zero_wrong() {
    let d = tmpdir("bench");
    let o = run(
        &["bench", "--trials", "35", "--json", "--fail-on-wrong"],
        &d,
    );
    assert!(o.status.success());
    let s = String::from_utf8(o.stdout).unwrap();
    assert!(s.contains("\"wrong\":0,"), "{s}");
}
