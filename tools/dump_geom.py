"""Dump de vertices das pecas de roupa para ajuste de geometria."""

import os
import bpy

BLEND = r"D:\aether_engine\target\psx_demon.blend"
NAMES = ["PSX_Calca_Pernas", "PSX_Calca_Quadril", "PSX_Calca_Bolsos", "PSX_Coturnos"]

if os.path.normcase(os.path.abspath(bpy.data.filepath)) != os.path.normcase(os.path.abspath(BLEND)):
    bpy.ops.wm.open_mainfile(filepath=BLEND)

for name in NAMES:
    obj = bpy.data.objects[name]
    vs = [tuple(round(float(c), 3) for c in v.co) for v in obj.data.vertices]
    print("===", name, "verts", len(vs))
    for i in range(0, len(vs), 4):
        print(" ", vs[i:i + 4])
