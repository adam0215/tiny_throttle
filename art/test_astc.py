"""Exercise the offline texture formats without installing an encoder."""
from pathlib import Path
import runpy
import struct
import subprocess
import tempfile
import unittest

import astc
from asset_io import cache_key, cache_read, cache_write, publish

AUDIT = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scripts/check-astc"))


class TextureTests(unittest.TestCase):
    def test_sky_decoder(self):
        source = Path(__file__).resolve().parents[1] / "scripts/skies.rs"
        with tempfile.TemporaryDirectory() as work:
            program = Path(work) / "skies"
            subprocess.run(["rustc", "--edition", "2024", "--test", source, "-o", program], check=True)
            subprocess.run([program, "--quiet"], check=True)

    def test_astc_includes_a_full_block_for_tails_and_partial_rows(self):
        for width, height, tile, size in [(1, 1, 4, 16), (17, 7, 8, 48)]:
            data = bytes([0x13, 0xab, 0xa1, 0x5c, tile, tile, 1, width, 0, 0,
                          height, 0, 0, 1, 0, 0]) + bytes(size)
            self.assertEqual(astc.payload(data, width, height, tile), bytes(size))
            for i in range(16):
                bad = bytearray(data)
                bad[i] ^= 1
                with self.assertRaises(ValueError):
                    astc.payload(bad, width, height, tile)
            for bad in (data[:-1], data + bytes(1)):
                with self.assertRaises(ValueError):
                    astc.payload(bad, width, height, tile)

    def test_decoded_row_padding_and_grayscale_alpha(self):
        for fmt, pixel, expected in [
            (0x1903, [32], [32, 32, 32, 255]),
            (0x8227, [53, 12], [53, 53, 53, 12]),
            (0x1907, [5, 6, 7], [5, 6, 7, 255]),
            (0x1908, [1, 2, 3, 4], [1, 2, 3, 4]),
        ]:
            row = bytes(pixel * 2)
            row += bytes([123]) * (-len(row) % 4)
            header = astc.KTX.pack(astc.MAGIC, 0x04030201, 0x1401, 1, fmt, 0x8058,
                                   fmt, 2, 2, 0, 0, 1, 1, 0, len(row) * 2)
            self.assertEqual(astc.decoded(header + row * 2, 2), bytes(expected * 4))

    def test_truncation_wrong_geometry_and_invalid_pitch(self):
        data = astc.texture(bytes(16), 2, 2)
        for bad in (data[:32], data[:-1], data[:64] + struct.pack("<I", 15) + bytes(15),
                    data[:64] + struct.pack("<I", 24) + bytes(24)):
            with self.assertRaises(ValueError):
                astc.decoded(bad, 2)
        for offset in (0, 12, 16, 20, 24, 36, 40, 44, 48, 52, 56, 60):
            bad = bytearray(data)
            bad[offset] ^= 32
            with self.assertRaises(ValueError):
                astc.decoded(bad, 2)

    def test_per_channel_percentile_and_combined_psnr(self):
        raw = bytes(80)
        restored = bytearray(raw)
        restored[0], restored[3], restored[7] = 60, 15, 15
        bins = AUDIT["histogram"]()
        AUDIT["measure"](bins, raw, restored)
        report = AUDIT["metrics"](bins)
        self.assertEqual(list(report["p95_abs_error_u8"].values()), [0, 0, 0, 15])
        self.assertEqual(report["max_abs_error_u8"], 60)
        self.assertEqual(report["rgba_psnr_db"], 31.09)
        bins = AUDIT["histogram"]()
        AUDIT["measure"](bins, raw, raw)
        self.assertIsNone(AUDIT["metrics"](bins)["rgba_psnr_db"])

    def test_verification_leaves_missing_and_stale_outputs_alone(self):
        with tempfile.TemporaryDirectory() as work:
            path = Path(work) / "asset"
            with self.assertRaises(ValueError):
                publish(path, b"a", verify=True)
            self.assertFalse(path.exists())
            publish(path, b"a")
            old = path.stat().st_ino
            publish(path, b"a")
            publish(path, b"a", verify=True)
            self.assertEqual(old, path.stat().st_ino)
            with self.assertRaises(ValueError):
                publish(path, b"b", verify=True)
            self.assertEqual(path.read_bytes(), b"a")

    def test_cache_checks_boundaries_lengths_and_contents(self):
        self.assertNotEqual(cache_key(b"a", b"bc"), cache_key(b"ab", b"c"))
        self.assertNotEqual(cache_key(b"a", b"b"), cache_key(b"b", b"a"))
        with tempfile.TemporaryDirectory() as work:
            path = Path(work) / "layer"
            self.assertIsNone(cache_read(path, 3))
            cache_write(path, b"abc")
            self.assertEqual(cache_read(path, 3), b"abc")
            for size in (2, 4):
                self.assertIsNone(cache_read(path, size))
            path.write_bytes(b"abd")
            self.assertIsNone(cache_read(path, 3))
            cache_write(path, b"abc")
            path.with_name("layer.sha256").write_bytes(b"0" * 64)
            self.assertIsNone(cache_read(path, 3))


if __name__ == "__main__":
    unittest.main()
