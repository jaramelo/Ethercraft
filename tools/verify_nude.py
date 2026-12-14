"""Verifica o blend final salvo."""

import os
import bpy

BLEND = r"D:\aether_engine\target\psx_demon_nu.blend"
bpy.ops.wm.open_mainfile(filepath=BLEND)

print("ARQUIVO:", bpy.data.filepath)
for name in ["PSX_Tronco", "PSX_Calca_Pernas", "PSX_Calca_Quadril", "PSX_Coturnos", "PSX_Calca_Bolsos"]:
    obj = bpy.data.objects.get(name)
    if obj:
        mats = [s.material.name for s in obj.material_slots if s.material]
        print(name, "| mat:", mats, "| render:", not obj.hide_render)

for img in bpy.data.images:
    if "nude" in img.name.lower():
        print("IMAGEM:", img.name, "| packed:", bool(img.packed_file), "| size:", img.size[:])
