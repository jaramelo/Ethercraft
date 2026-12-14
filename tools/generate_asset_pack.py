"""Deterministic, dependency-free speculative-biology assets (PNG + PCM WAV).

Run: python tools/generate_asset_pack.py
Color textures are sRGB; ORM and emission masks are linear data.
"""
import math
import json
from pathlib import Path
import random
import struct
import wave
import zlib

ROOT = Path(__file__).resolve().parents[1] / 'assets' / 'seed_world'
SIZE = 64
PALETTES = {
    'biomes/basalt': ((43, 47, 53), 'rock', .94, .05),
    'biomes/ferric_regolith': ((119, 62, 37), 'rock', .97, .25),
    'biomes/ancient_ice': ((97, 169, 194), 'vein', .28, .0),
    'flora/thermal_trunk': ((47, 39, 38), 'fiber', .89, .0),
    'flora/chlororubin_foliage': ((16, 14, 24), 'fiber', .85, .0),
    'flora/silica_cactoid': ((144, 151, 131), 'vein', .45, .0),
    'flora/cryptobiotic_moss': ((64, 48, 69), 'rock', .96, .0),
    'fauna/metal_chitin': ((76, 57, 42), 'plate', .62, .2),
    'fauna/glider_cuticle': ((147, 120, 139), 'fiber', .73, .0),
    'fauna/annelid_segments': ((93, 49, 51), 'plate', .82, .0),
    'fauna/acoustic_carapace': ((56, 66, 72), 'plate', .67, .1),
    'liquids/mineral_brine': ((39, 105, 123), 'wave', .16, .0),
    'liquids/liquid_methane': ((103, 73, 32), 'wave', .12, .0),
    'liquids/corrosive_solution': ((137, 144, 49), 'wave', .2, .0),
    'liquids/cryogenic_nitrogen': ((145, 185, 200), 'wave', .1, .0),
    'structures/oxidized_panel': ((80, 77, 65), 'plate', .7, .7),
    'structures/pressure_bulkhead': ((84, 99, 107), 'plate', .48, .85),
    'structures/crt_phosphor': ((5, 52, 24), 'crt', .34, .0),
    'particles/dust': ((159, 122, 81), 'sprite', .9, .0),
    'particles/ice': ((183, 220, 240), 'sprite', .3, .0),
    'particles/plasma': ((87, 166, 255), 'sprite', .2, .0),
    'particles/spark': ((255, 179, 51), 'sprite', .4, .0),
}


def png(path, width, height, pixels):
    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
    path.parent.mkdir(parents=True, exist_ok=True)
    rows = b''.join(b'\0' + bytes(pixels[y * width * 4:(y + 1) * width * 4]) for y in range(height))
    path.write_bytes(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 6, 0, 0, 0))
                     + chunk(b'IDAT', zlib.compress(rows)) + chunk(b'IEND', b''))


def texture(name, base, style, roughness, metal):
    rng = random.Random(name)
    color, orm, emission, heights = [], [], [], []
    for y in range(SIZE):
        for x in range(SIZE):
            u, v = x / SIZE * math.tau, y / SIZE * math.tau
            # Periodic microdetail avoids an unrelated random seam on repeat.
            noise = 3 * math.sin(19 * u + 7 * v) + 3 * math.cos(13 * v - 11 * u)
            field = math.sin(u * 5 + math.sin(v * 3)) * 12 + noise
            glow = 0
            if style == 'fiber':
                field = math.sin(u * 12 + math.sin(v * 2)) * 14 + noise
            elif style == 'plate':
                field = -35 if x % 32 < 2 or y % 16 < 2 else noise
                if x % 32 in (5, 27) and y % 16 in (5, 11):
                    field = 24
            elif style == 'wave':
                field = 17 * math.sin(u * 3 + math.sin(v * 4)) + 6 * math.cos(v * 7)
            elif style == 'vein':
                field = 44 if abs(math.sin(u * 3 + math.sin(v * 2))) < .13 else noise
            elif style == 'crt':
                glow = 220 if 8 < x < 56 and 10 < y < 54 and y % 8 in (1, 2) else 0
                field = glow * .4 - (12 if y % 2 == 0 else 0)
            alpha = 255
            if style == 'sprite':
                sx, sy = (x + .5 - 32) / 32, (y + .5 - 32) / 32
                if name.endswith('spark'):
                    radius = math.hypot(sx * 5, sy)
                elif name.endswith('ice'):
                    radius = (abs(sx) + abs(sy)) * 1.3
                elif name.endswith('plasma'):
                    radius = math.hypot(sx * 1.8, sy * .85)
                else:
                    radius = math.hypot(sx, sy)
                alpha = int(max(0, 1 - radius) ** 2 * 255)
                glow = 255 if name.endswith(('spark', 'plasma')) else 0
            height = max(0, min(1, .5 + field / 100))
            heights.append(height)
            color.extend([max(0, min(255, int(c + field))) for c in base] + [alpha])
            ao = int(255 * (.72 + .28 * height))
            rough = max(.02, min(1, roughness + (height - .5) * .16))
            metallic = metal * (.45 if style == 'plate' and field < -20 else 1)
            orm.extend([ao, int(rough * 255), int(metallic * 255), 255])
            emission.extend([glow, glow, glow, alpha])
    normal = normal_map(heights)
    height_pixels = [c for h in heights for c in (int(h * 255),) * 3 + (255,)]
    for suffix, data in [('albedo', color), ('orm', orm), ('emission', emission),
                         ('normal', normal), ('height', height_pixels)]:
        png(ROOT / f'{name}_{suffix}.png', SIZE, SIZE, data)
    return color


def normal_map(heights):
    """Tangent-space +Y normal map, wrapped central differences."""
    pixels = []
    for y in range(SIZE):
        for x in range(SIZE):
            dx = heights[y * SIZE + (x + 1) % SIZE] - heights[y * SIZE + (x - 1) % SIZE]
            dy = heights[((y + 1) % SIZE) * SIZE + x] - heights[((y - 1) % SIZE) * SIZE + x]
            n = (-dx * 2, -dy * 2, 1)
            length = math.sqrt(sum(c * c for c in n))
            pixels.extend([int((c / length * .5 + .5) * 255) for c in n] + [255])
    return pixels


def preview(materials):
    """Albedo contact sheet; material order is recorded in manifest.json."""
    columns, cell = 6, SIZE + 8
    rows = math.ceil(len(materials) / columns)
    width, height = columns * cell, rows * cell
    pixels = [12, 14, 18, 255] * width * height
    for index, material in enumerate(materials):
        ox, oy = index % columns * cell + 4, index // columns * cell + 4
        for y in range(SIZE):
            for x in range(SIZE):
                source = (y * SIZE + x) * 4
                dest = ((oy + y) * width + ox + x) * 4
                alpha = material[source + 3] / 255
                bg = 32 if (x // 8 + y // 8) % 2 else 64
                pixels[dest:dest + 4] = [int(material[source + c] * alpha + bg * (1 - alpha))
                                         for c in range(3)] + [255]
    png(ROOT / 'preview.png', width, height, pixels)


def sky(name, zenith, horizon, night=False):
    rng = random.Random(name)
    pixels = []
    for y in range(128):
        blend = (y / 127) ** 3
        for _ in range(256):
            star = 160 if night and rng.random() > .998 else 0
            pixels.extend([min(255, int(a * (1 - blend) + b * blend) + star)
                           for a, b in zip(zenith, horizon)] + [255])
    png(ROOT / f'sky/{name}.png', 256, 128, pixels)


def sound(name, frequency, noise_level, pulse=False):
    rng = random.Random(name)
    rate = 22050
    samples = bytearray()
    for i in range(rate * 2):
        t = i / rate
        fade = min(1, t * 20, (2 - t) * 20)
        envelope = math.exp(-18 * (t % .25)) if pulse else 1
        value = (.17 * math.sin(math.tau * frequency * t) + rng.uniform(-1, 1) * noise_level) * fade * envelope
        samples.extend(struct.pack('<h', int(max(-1, min(1, value)) * 32767)))
    path = ROOT / f'audio/{name}.wav'
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), 'wb') as output:
        output.setparams((1, 2, rate, 0, 'NONE', 'not compressed'))
        output.writeframes(samples)


def main():
    materials = []
    for name, args in PALETTES.items():
        materials.append(texture(name, *args))
    preview(materials)
    manifest = {'version': 2, 'size': SIZE, 'normal_convention': 'tangent-space +Y',
                'preview_columns': 6, 'materials': [
                    {'name': name, 'maps': {suffix: f'{name}_{suffix}.png'
                     for suffix in ('albedo', 'normal', 'height', 'orm', 'emission')}}
                    for name in PALETTES]}
    (ROOT / 'manifest.json').write_text(json.dumps(manifest, indent=2), encoding='utf-8')
    sky('hydrocarbon_day', (113, 64, 22), (210, 101, 30))
    sky('sulfur_day', (80, 88, 46), (181, 173, 102))
    sky('thin_atmosphere_day', (20, 24, 70), (117, 68, 112))
    sky('night', (1, 2, 6), (12, 9, 22), True)
    sound('suit_fan', 90, .018)
    sound('reactor_hum', 55, .035)
    sound('mining_contact', 670, .16, True)
    sound('geiger_warning', 1500, .12, True)
    print(f'Generated {len(PALETTES) * 5 + 5} PNGs, manifest and 4 WAV sounds in {ROOT}')


if __name__ == '__main__':
    main()
