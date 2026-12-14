"""Aplica o atlas nude no PSX_Demon e salva psx_demon_nu.blend."""

import os
import bpy

BASE = r"D:\aether_engine\target"
BLEND = os.path.join(BASE, "psx_demon.blend")
IMG = os.path.join(BASE, "textures", "atlas_rgba_nude.png")
OUT = os.path.join(BASE, "psx_demon_nu.blend")
PREVIEW = os.path.join(BASE, "demon_preview")
MESHES = [
    "PSX_Calca_Bolsos", "PSX_Calca_Pernas", "PSX_Calca_Quadril",
    "PSX_Coturnos", "PSX_Tronco", "PSX_Pescoco",
]
CAMS = ["Cam_Front", "Cam_34", "Cam_Face", "Cam_Side"]


def main():
    if os.path.normcase(os.path.abspath(bpy.data.filepath)) != os.path.normcase(os.path.abspath(BLEND)):
        bpy.ops.wm.open_mainfile(filepath=BLEND)

    image = bpy.data.images.load(IMG, check_existing=True)
    image.pack()

    base_mat = bpy.data.materials.get("PSX_Atlas")
    mat = base_mat.copy()
    mat.name = "PSX_Atlas_Nude"
    count = 0
    for node in mat.node_tree.nodes:
        if node.type == "TEX_IMAGE" and node.image and "atlas" in node.image.name.lower():
            node.image = image
            count += 1
    print("Nos de imagem trocados:", count)

    for name in MESHES:
        obj = bpy.data.objects.get(name)
        if not obj or obj.type != "MESH":
            print("AVISO: objeto ausente", name)
            continue
        obj.data.materials.clear()
        obj.data.materials.append(mat)
        print("Material aplicado:", name)

    # preview
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light = "STUDIO"
    scene.display.shading.color_type = "TEXTURE"
    scene.display.shading.show_shadows = True
    scene.display.shading.background_type = "VIEWPORT"
    scene.display.shading.background_color = (0.12, 0.12, 0.14)
    scene.render.resolution_x = 640
    scene.render.resolution_y = 640
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"

    floor = bpy.data.objects.get("Studio_Floor")
    if floor:
        floor.hide_render = True
    os.makedirs(PREVIEW, exist_ok=True)
    for cam_name in CAMS:
        cam = bpy.data.objects.get(cam_name)
        if not cam:
            continue
        scene.camera = cam
        path = os.path.join(PREVIEW, "nu_%s.png" % cam_name)
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        print("RENDER:", path)
    if floor:
        floor.hide_render = False

    bpy.ops.wm.save_as_mainfile(filepath=OUT)
    print("SALVO:", OUT)


if __name__ == "__main__":
    main()
