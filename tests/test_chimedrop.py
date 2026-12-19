"""Unit tests for ChimeDrop (exempt from the 300-line Sprint count)."""

import os
import tempfile
import unittest
import wave

import chimedrop


class TestWavAndCliBase(unittest.TestCase):
    """Verify WAV I/O, corrupt channel simulator, and hostile input handling."""

    def test_wav_roundtrip_and_corrupt(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            clean = os.path.join(tmp, "clean.wav")
            noisy = os.path.join(tmp, "noisy.wav")
            samples = [0.25, -0.5, 0.75, 0.0] * 100
            chimedrop.write_wav(clean, samples)
            loaded = chimedrop.read_wav(clean)
            self.assertEqual(len(loaded), len(samples))
            for orig, read_back in zip(samples, loaded):
                self.assertAlmostEqual(orig, read_back, places=3)

            chimedrop.corrupt_audio(clean, noisy, noise=0.05, clip=0.6, delay=0.1, seed=7)
            damaged = chimedrop.read_wav(noisy)
            expected_pad = int(round(0.1 * chimedrop.SAMPLE_RATE))
            self.assertEqual(len(damaged), len(samples) + expected_pad)

    def test_rejects_missing_or_invalid_wav(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            missing = os.path.join(tmp, "missing.wav")
            with self.assertRaises(ValueError):
                chimedrop.read_wav(missing)

            bad_rate = os.path.join(tmp, "bad_rate.wav")
            with wave.open(bad_rate, "wb") as wf:
                wf.setnchannels(1)
                wf.setsampwidth(2)
                wf.setframerate(8000)
                wf.writeframes(b"\x00\x00" * 100)
            with self.assertRaises(ValueError):
                chimedrop.read_wav(bad_rate)

    def test_encode_rejects_empty_and_oversized_input(self) -> None:
        with self.assertRaises(ValueError):
            chimedrop.encode_message("", "unused.wav")
        with self.assertRaises(ValueError):
            chimedrop.encode_message("x" * (chimedrop.MAX_PAYLOAD_BYTES + 1), "unused.wav")

    def test_cli_returns_clean_error_on_empty_message(self) -> None:
        rc = chimedrop.main(["encode", "", "unused.wav"])
        self.assertEqual(rc, 1)


if __name__ == "__main__":
    unittest.main()
