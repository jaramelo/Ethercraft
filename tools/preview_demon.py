"""Renderiza o PSX_Demon antes/depois de esconder a roupa e extrai texturas embutidas."""

import os
import bpy

BLEND = r"D:\aether_engine\target\psx_demon.blend"
OUTDIR = r"D:\aether_engine\target\demon_preview"
CLOTHES = ["PSX_Calca_Bolsos", "PSX_Calca_Pernas", "PSX_Calca_Quadril", "PSX_Coturnos"]
CAMS = ["Cam_Front", "Cam_Face", "Cam_Side", "Cam_34"]


def setup():
    if os.path.normcase(os.path.abspath(bpy.data.filepath)) != os.path.normcase(os.path.abspath(BLEND)):
        bpy.ops.wm.open_mainfile(filepath=BLEND)

    # extrai imagens embutidas para target/textures
    texdir = os.path.join(os.path.dirname(BLEND), "textures")
    os.makedirs(texdir, exist_ok=True)
    for img in bpy.data.images:
        if img.packed_file:
            dest = os.path.join(texdir, os.path.basename(bpy.path.abspath(img.filepath) or img.name))
            try:
                img.filepath_raw = dest
                img.file_format = "PNG" if "rgba" in img.name.lower() else img.file_format
                img.save()
                print("TEXTURA_EXTRAIDA:", dest, img.size[:])
            except Exception as e:
                print("FALHA_TEXTURA:", img.name, e)
        else:
            print("TEXTURA_EXTERNA:", img.name, img.filepath, "existe=", os.path.isfile(bpy.path.abspath(img.filepath)))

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
    scene.render.film_transparent = False

    # esconde o chao e as luzes para nao atrapalhar
    for obj in bpy.data.objects:
        if obj.name == "Studio_Floor":
            obj.hide_render = True

    os.makedirs(OUTDIR, exist_ok=True)


def dump_uvs():
    print("=== UVs / VERTICES DAS ROUPAS ===")
    for name in CLOTHES:
        obj = bpy.data.objects.get(name)
        if not obj:
            continue
        mesh = obj.data
        uv = mesh.uv_layers.active
        coords = [tuple(round(v, 3) for v in d.uv) for d in uv.data] if uv else []
        xs = [c[0] for c in coords]
        ys = [c[1] for c in coords]
        print("%s verts=%d uv_range U[%s..%s] V[%s..%s]" % (
            name, len(mesh.vertices),
            min(xs) if xs else "-", max(xs) if xs else "-",
            min(ys) if ys else "-", max(ys) if ys else "-",
        ))


def render(tag, hide):
    for name in CLOTHES:
        obj = bpy.data.objects.get(name)
        if obj:
            obj.hide_render = hide
            obj.hide_viewport = hide
    for cam_name in CAMS:
        cam = bpy.data.objects.get(cam_name)
        if not cam or cam.type != "CAMERA":
            continue
        bpy.context.scene.camera = cam
        path = os.path.join(OUTDIR, "%s_%s.png" % (tag, cam_name))
        bpy.context.scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        print("RENDER:", path)


def main():
    setup()
    dump_uvs()
    render("before", False)
    render("after", True)


if __name__ == "__main__":
    main()
