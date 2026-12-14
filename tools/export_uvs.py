"""Exporta os poligonos UV de cada mesh para JSON (coordenadas em pixels da imagem)."""

import os
import json
import bpy

BLEND = r"D:\aether_engine\target\psx_demon.blend"
OUT = r"D:\aether_engine\target\demon_preview\uvs.json"


def main():
    if os.path.normcase(os.path.abspath(bpy.data.filepath)) != os.path.normcase(os.path.abspath(BLEND)):
        bpy.ops.wm.open_mainfile(filepath=BLEND)

    data = {}
    for obj in bpy.data.objects:
        if obj.type != "MESH" or obj.name == "Studio_Floor":
            continue
        mesh = obj.data
        uv = mesh.uv_layers.active
        if not uv:
            continue
        w = h = 1024
        faces = []
        for poly in mesh.polygons:
            coords = []
            for li in poly.loop_indices:
                u, v = uv.data[li].uv
                coords.append([round(u * w, 2), round((1.0 - v) * h, 2)])
            faces.append(coords)
        data[obj.name] = faces

    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump(data, f)
    print("UVs exportados:", OUT, "meshes:", len(data))


if __name__ == "__main__":
    main()
