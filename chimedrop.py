#!/usr/bin/env python3
"""ChimeDrop: encode short text into wind-chime audio and decode it reliably.

Code Olympics Winter Championship 2026 — Sprint discipline (stdlib only, <= 300 lines).
"""

import argparse
import math
import random
import struct
import sys
import wave
import zlib

SAMPLE_RATE = 16000
MAX_AMP = 32767
MAX_PAYLOAD_BYTES = 64
SYMBOL_MS = 25
SYMBOL_SAMPLES = SAMPLE_RATE * SYMBOL_MS // 1000

# C-major pentatonic scale (Hz) for musical data symbols, plus 2-note preamble.
SCALE_FREQS = (523.25, 587.33, 659.25, 783.99, 880.00)
PREAMBLE_FREQS = (1046.50, 1318.51)


def read_wav(path: str) -> list[float]:
    """Read a mono/stereo 16-bit PCM WAV file into normalized samples in [-1.0, 1.0]."""
    try:
        with wave.open(path, "rb") as wf:
            channels = wf.getnchannels()
            width = wf.getsampwidth()
            rate = wf.getframerate()
            frames = wf.readframes(wf.getnframes())
    except (OSError, wave.Error, EOFError) as exc:
        raise ValueError(f"cannot read WAV '{path}': {exc}") from exc

    if width != 2 or rate != SAMPLE_RATE or channels not in (1, 2):
        raise ValueError(
            f"unsupported WAV format (need 16-bit PCM, {SAMPLE_RATE} Hz, 1-2 ch; "
            f"got {width * 8}-bit, {rate} Hz, {channels} ch)"
        )

    total_ints = len(frames) // 2
    if total_ints == 0:
        raise ValueError(f"WAV file '{path}' contains no audio samples")

    pcm = struct.unpack(f"<{total_ints}h", frames)
    if channels == 2:
        return [((pcm[i] + pcm[i + 1]) * 0.5) / MAX_AMP for i in range(0, total_ints - 1, 2)]
    return [sample / MAX_AMP for sample in pcm]


def write_wav(path: str, samples: list[float]) -> None:
    """Write normalized mono samples in [-1.0, 1.0] to a 16-bit PCM WAV file."""
    clamped = [max(-MAX_AMP, min(MAX_AMP, int(round(s * MAX_AMP)))) for s in samples]
    raw = struct.pack(f"<{len(clamped)}h", *clamped)
    try:
        with wave.open(path, "wb") as wf:
            wf.setnchannels(1)
            wf.setsampwidth(2)
            wf.setframerate(SAMPLE_RATE)
            wf.writeframes(raw)
    except OSError as exc:
        raise ValueError(f"cannot write WAV '{path}': {exc}") from exc


def encode_message(text: str, out_path: str) -> int:
    """Encode short UTF-8 text into a wind-chime WAV file; return total sample count."""
    data = text.encode("utf-8")
    if not data or len(data) > MAX_PAYLOAD_BYTES:
        raise ValueError(f"message must be 1..{MAX_PAYLOAD_BYTES} UTF-8 bytes (got {len(data)})")
    # TODO: frame (len + data + zlib.crc32), Hamming(7,4) encode, synthesize chime + preamble, write_wav.
    raise NotImplementedError("encode_message is not implemented yet")


def corrupt_audio(
    in_path: str,
    out_path: str,
    noise: float = 0.08,
    clip: float = 0.75,
    delay: float = 0.15,
    seed: int = 42,
) -> None:
    """Apply additive noise, clipping distortion, and leading silence delay to a WAV file."""
    samples = read_wav(in_path)
    rng = random.Random(seed)
    pad = [0.0] * max(0, int(round(delay * SAMPLE_RATE)))
    damaged = [max(-clip, min(clip, s + rng.gauss(0.0, noise))) for s in samples]
    write_wav(out_path, pad + damaged)


def decode_message(in_path: str) -> tuple[str, int]:
    """Decode a chime WAV file; return (message, repaired_bit_errors) or raise ValueError."""
    samples = read_wav(in_path)
    if len(samples) < SYMBOL_SAMPLES * 2:
        raise ValueError("audio too short to contain preamble and payload")
    # TODO: preamble Goertzel sync, slot detection, Hamming(7,4) repair, CRC32 check.
    raise NotImplementedError("decode_message is not implemented yet")


def build_parser() -> argparse.ArgumentParser:
    """Build the CLI argument parser for encode, corrupt, and decode."""
    parser = argparse.ArgumentParser(prog="chimedrop", description="Musical acoustic text encoder/decoder.")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_enc = sub.add_parser("encode", help="Encode text into a wind-chime WAV file.")
    p_enc.add_argument("text", help="Short message to encode (1..64 UTF-8 bytes).")
    p_enc.add_argument("out_wav", help="Output WAV path.")

    p_cor = sub.add_parser("corrupt", help="Add noise, clipping, and delay to a WAV file.")
    p_cor.add_argument("in_wav", help="Input WAV path.")
    p_cor.add_argument("out_wav", help="Output damaged WAV path.")
    p_cor.add_argument("--noise", type=float, default=0.08, help="Gaussian noise stddev (default: 0.08).")
    p_cor.add_argument("--clip", type=float, default=0.75, help="Amplitude clip threshold (default: 0.75).")
    p_cor.add_argument("--delay", type=float, default=0.15, help="Leading silence in seconds (default: 0.15).")
    p_cor.add_argument("--seed", type=int, default=42, help="PRNG seed for repeatable noise.")

    p_dec = sub.add_parser("decode", help="Decode text from a wind-chime WAV file.")
    p_dec.add_argument("in_wav", help="Input WAV path.")
    return parser


def main(argv: list[str] | None = None) -> int:
    """CLI entrypoint; returns 0 on success and 1 on clean failure."""
    args = build_parser().parse_args(argv)
    try:
        if args.cmd == "encode":
            n_samples = encode_message(args.text, args.out_wav)
            print(f"Encoded {n_samples / SAMPLE_RATE:.2f}s chime -> {args.out_wav}")
        elif args.cmd == "corrupt":
            corrupt_audio(args.in_wav, args.out_wav, args.noise, args.clip, args.delay, args.seed)
            print(f"Corrupted audio -> {args.out_wav}")
        elif args.cmd == "decode":
            text, repaired = decode_message(args.in_wav)
            print(text)
            print(f"[ok: {repaired} bit error(s) repaired]", file=sys.stderr)
        return 0
    except (ValueError, NotImplementedError) as exc:
        print(f"failed: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
