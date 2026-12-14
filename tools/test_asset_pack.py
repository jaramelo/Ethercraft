"""Run with python -m unittest discover -s tools -p test_asset_pack.py."""
import tempfile
from pathlib import Path
import unittest
import generate_asset_pack as pack


class AssetTests(unittest.TestCase):
    def test_flat_normal_faces_out(self):
        pixels = pack.normal_map([.5] * pack.SIZE ** 2)
        self.assertEqual(pixels[:4], [127, 127, 255, 255])
        self.assertEqual(len(pixels), pack.SIZE ** 2 * 4)

    def test_materials_are_deterministic_and_complete(self):
        old_root = pack.ROOT
        with tempfile.TemporaryDirectory() as directory:
            pack.ROOT = Path(directory)
            try:
                for name, args in pack.PALETTES.items():
                    pixels = pack.texture(name, *args)
                    first = {p.name: p.read_bytes() for p in pack.ROOT.rglob('*.png')}
                    self.assertEqual(pixels, pack.texture(name, *args))
                    self.assertTrue(all(p.read_bytes() == first[p.name] for p in pack.ROOT.rglob('*.png')))
                    for suffix in ('albedo', 'normal', 'height', 'orm', 'emission'):
                        self.assertTrue((pack.ROOT / f'{name}_{suffix}.png').is_file())
                    if name.startswith('particles/'):
                        self.assertEqual(pixels[3], 0)
                        self.assertGreater(max(pixels[3::4]), 100)
            finally:
                pack.ROOT = old_root


if __name__ == '__main__':
    unittest.main()
