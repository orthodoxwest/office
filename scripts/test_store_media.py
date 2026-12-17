#!/usr/bin/env python3
"""Tests for the store media composer and compliance validator (tools/genstoremedia.py)."""

import importlib.util
import itertools
import pathlib
import sys
import tempfile
import unittest

try:
    import fontTools  # noqa: F401
    import numpy  # noqa: F401
    import scipy  # noqa: F401
    from PIL import Image, ImageDraw
    HAVE_DEPS = True
except ImportError:
    HAVE_DEPS = False

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "tools/genstoremedia.py"


def load_module():
    spec = importlib.util.spec_from_file_location("genstoremedia", SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = mod
    spec.loader.exec_module(mod)
    return mod


@unittest.skipUnless(HAVE_DEPS, "tools/requirements.txt not installed")
class StoreMediaTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mod = load_module()

    def make_sample(self, path: pathlib.Path, size: tuple[int, int]) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        img = Image.new("RGBA", size, (250, 243, 233, 255))
        d = ImageDraw.Draw(img)
        d.rectangle((size[0] // 8, size[1] // 6, size[0] * 7 // 8, size[1] * 5 // 6), outline=(168, 90, 72, 255), width=6)
        d.text((size[0] // 4, size[1] // 3), "Daily Office", fill=(36, 28, 23, 255))
        img.save(path)

    def test_catalog_consistency_and_alternating_dark_cadence(self):
        m = self.mod
        self.assertEqual(set(m.IOS_ORDER), set(m.PLATES))
        self.assertLessEqual(len(m.IOS_ORDER), 10)
        self.assertLessEqual(len(m.PLAY_ORDER), 8)
        self.assertEqual(set(m.PLAY_ORDER) | set(m.PLAY_ALTERNATES), set(m.PLATES))
        # No two consecutive dark plates on either store.
        for label, order in (("ios", m.IOS_ORDER), ("play", m.PLAY_ORDER)):
            for a, b in itertools.pairwise(order):
                self.assertFalse(m.PLATES[a].dark and m.PLATES[b].dark, f"{label}: consecutive dark plates {a}, {b}")

    def test_ios_and_play_pipelines_produce_valid_rgb_assets(self):
        m = self.mod
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            # Synthetic raw iOS sets (RGBA to prove alpha stripping).
            ios_raw = root / "ios-raw"
            for folder, size in m.IOS_SIZES.items():
                for slug in m.IOS_ORDER:
                    self.make_sample(ios_raw / folder / f"{slug}.png", size)
            ios_out = root / "ios-out"
            m.build_ios(ios_raw, ios_out, with_creative=False)
            self.assertEqual(m.validate_tree(ios_out), [])

            # Synthetic raw Android sets (RGBA as Roborazzi writes).
            play_raw = root / "play-raw"
            pfx_map = {"phone": "phone", "tablet-7": "tablet7", "tablet-10": "tablet10"}
            for folder, size in m.PLAY_SIZES.items():
                for slug in m.PLAY_ORDER + m.PLAY_ALTERNATES:
                    self.make_sample(play_raw / f"{pfx_map[folder]}-{slug}.png", size)
            play_out = root / "play-out"
            m.build_play(play_raw, play_out, with_banners=False)
            self.assertEqual(m.validate_tree(play_out), [])

            # Verify alternates exist and are RGB.
            alt = play_out / "alternates/phone-alt-home-apse.png"
            self.assertTrue(alt.is_file())
            with Image.open(alt) as im:
                self.assertEqual((im.mode, im.size), ("RGB", m.PLAY_SIZES["phone"]))

    def test_validator_rejects_alpha_and_wrong_dimensions(self):
        m = self.mod
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            p = root / "feature-graphic-1024x500.png"
            self.make_sample(p, (1024, 500))  # RGBA
            errs = m.validate_tree(root)
            self.assertTrue(any("expected 'RGB'" in e for e in errs), errs)

            Image.new("RGB", (800, 400), (20, 30, 40)).save(p)
            errs = m.validate_tree(root)
            self.assertTrue(any("(1024, 500)" in e for e in errs), errs)


if __name__ == "__main__":
    unittest.main()
