"""Ajusta a geometria: remove bolsos, afina pernas e transforma botas em pés."""

import os
import bpy

BASE = r"D:\aether_engine\target"
BLEND = os.path.join(BASE, "psx_demon_nu.blend")
PREVIEW = os.path.join(BASE, "demon_preview")
CAMS = ["Cam_Front", "Cam_34", "Cam_Side"]


def leg_center_x(z, side):
    # perna direita: centro x ~0.066 no quadril, ~0.104 no tornozelo
    t = max(0.0, min(1.0, (z - 0.13) / 0.47))
    return side * (0.104 - t * 0.038)


def main():
    if os.path.normcase(os.path.abspath(bpy.data.filepath)) != os.path.normcase(os.path.abspath(BLEND)):
        bpy.ops.wm.open_mainfile(filepath=BLEND)

    # 1) bolsos: some com eles (objeto separado)
    pockets = bpy.data.objects.get("PSX_Calca_Bolsos")
    if pockets:
        pockets.hide_render = True
        pockets.hide_viewport = True
        print("BOLSOS ESCONDIDOS")

    # 2) pernas: afina preservando o angulo natural
    legs = bpy.data.objects.get("PSX_Calca_Pernas")
    if legs:
        mesh = legs.data
        for i, v in enumerate(mesh.vertices):
            side = 1 if i < 40 else -1
            x, y, z = v.co
            cx = leg_center_x(z, side)
            t = max(0.0, min(1.0, (z - 0.13) / 0.47))
            f = 0.62 + 0.16 * t          # 0.62 no tornozelo, 0.78 no quadril
            v.co.x = cx + (x - cx) * f
            v.co.y = 0.01 + (y - 0.01) * f
        mesh.update()
        print("PERNAS AFINADAS")

    # 3) quadril: reduz o volume do cinto
    hip = bpy.data.objects.get("PSX_Calca_Quadril")
    if hip:
        for v in hip.data.vertices:
            x, y, z = v.co
            v.co.x = x * 0.88
            v.co.y = y * 0.88
        hip.data.update()
        print("QUADRIL AFINADO")

    # 4) botas -> pes: achata o cano e estreita
    boots = bpy.data.objects.get("PSX_Coturnos")
    if boots:
        for v in boots.data.vertices:
            x, y, z = v.co
            side = 1 if x > 0 else -1
            cx = side * 0.104
            v.co.x = cx + (x - cx) * 0.78
            if z > 0.10:
                v.co.z = 0.10 + (z - 0.10) * 0.35
        boots.data.update()
        print("BOTAS TRANSFORMADAS EM PES")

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
    for cam_name in CAMS:
        cam = bpy.data.objects.get(cam_name)
        if not cam:
            continue
        scene.camera = cam
        path = os.path.join(PREVIEW, "shaped_%s.png" % cam_name)
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        print("RENDER:", path)
    if floor:
        floor.hide_render = False

    bpy.ops.wm.save_as_mainfile(filepath=BLEND)
    print("SALVO:", BLEND)


if __name__ == "__main__":
    main()
