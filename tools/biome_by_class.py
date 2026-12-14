# -*- coding: utf-8 -*-
"""Imprime ids de bioma por classe, extraidos de src/universe/biome.rs."""
import collections
import io
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
text = io.open(os.path.join(ROOT, "src", "universe", "biome.rs"), encoding="utf-8").read()
pairs = re.findall(r"(?:def|fr)\(\s*(\d+),\s*\"[^\"]+\",\s*(?:BiomeClass::)?([A-Za-z]+)", text)
ALIAS = {"E": "ExoticBiosphere", "C": "CryoVolatileWorld", "T": "TidalLockedWorld",
         "A": "HyperAridWorld", "D": "DenseAtmosphereWorld", "R": "RadiationWorld",
         "M": "MetallicWorld", "O": "OceanIceWorld", "V": "VolcanicWorld", "H": "HydrocarbonWorld"}
pairs = [(i, ALIAS.get(c, c)) for i, c in pairs]
by = collections.defaultdict(list)
for i, c in pairs:
    by[c].append(int(i))
for k in sorted(by):
    print(k, by[k][:8], "total", len(by[k]))
