"""
Aplica uma textura em um modelo 3D usando Blender + bpy.

Como usar:
  1. Edite apenas o bloco CONFIG abaixo (principalmente TEXTURE_PATH).
  2. Rode:
       blender --background --python D:\aether_engine\tools\apply_texture.py

Funciona com .obj ou .blend.
"""

import os
import bpy

# ------------------------------- CONFIG --------------------------------------
MODEL_PATH   = r"D:\aether_engine\target\demo-chunk.obj"      # .obj ou .blend
TEXTURE_PATH = r"D:\aether_engine\target\SUA_TEXTURA.png"     # <<< TROQUE AQUI

OUTPUT_BLEND = r"D:\aether_engine\target\demo-chunk-textured.blend"
OUTPUT_OBJ   = r"D:\aether_engine\target\demo-chunk-textured.obj"  # "" = nao exportar OBJ

ONLY_MATERIAL = "block_1"   # troca so esse material (deixa os outros intactos). "" = troca todos
MAT_NAME      = "TexturedMaterial"
UV_SCALE      = 0.25        # repeticoes da textura por metro (usado ao gerar UV e no box mapping)
# -----------------------------------------------------------------------------


def clear_scene():
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)


def load_model():
    ext = os.path.splitext(MODEL_PATH)[1].lower()
    if ext == ".blend":
        bpy.ops.wm.open_mainfile(filepath=MODEL_PATH)
    elif ext == ".obj":
        clear_scene()
        # Blender 4.x / 3.3+ usa wm.obj_import; versoes antigas usam import_scene.obj
        if hasattr(bpy.ops.wm, "obj_import"):
            bpy.ops.wm.obj_import(filepath=MODEL_PATH)
        else:
            bpy.ops.import_scene.obj(filepath=MODEL_PATH)
    else:
        raise ValueError("Formato nao suportado: %s (use .obj ou .blend)" % ext)


def setup_material(mat, image):
    """Monta: TexCoord -> Mapping -> Image Texture (BOX) -> Principled -> Output."""
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    out.location = (520, 0)

    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (260, 0)

    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = image
    tex.projection = "BOX"       # mapeamento cubico: nao depende de UV
    tex.extension = "REPEAT"
    tex.location = (0, 0)

    mapping = nt.nodes.new("ShaderNodeMapping")
    mapping.inputs["Scale"].default_value = (UV_SCALE, UV_SCALE, UV_SCALE)
    mapping.location = (-230, 0)

    coord = nt.nodes.new("ShaderNodeTexCoord")
    coord.location = (-460, 0)

    nt.links.new(coord.outputs["Generated"], mapping.inputs["Vector"])
    nt.links.new(mapping.outputs["Vector"], tex.inputs["Vector"])
    nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])


def generate_planar_uvs(obj):
    """UVs planar por face (eixo dominante da normal). Necessario para exportar OBJ+MTL."""
    mesh = obj.data
    uv_layer = mesh.uv_layers.get("UVMap") or mesh.uv_layers.new(name="UVMap")
    mesh.uv_layers.active = uv_layer

    for poly in mesh.polygons:
        n = poly.normal
        axis = max(range(3), key=lambda i: abs(n[i]))
        u_axis, v_axis = [i for i in range(3) if i != axis]
        for loop_idx in poly.loop_indices:
            vi = mesh.loops[loop_idx].vertex_index
            co = mesh.vertices[vi].co
            uv_layer.data[loop_idx].uv = (co[u_axis] * UV_SCALE, co[v_axis] * UV_SCALE)


def main():
    if not os.path.isfile(TEXTURE_PATH):
        raise FileNotFoundError("Textura nao encontrada: %s" % TEXTURE_PATH)

    load_model()
    image = bpy.data.images.load(TEXTURE_PATH, check_existing=True)

    target = bpy.data.materials.get(ONLY_MATERIAL) if ONLY_MATERIAL else None
    if target is not None:
        setup_material(target, image)
        print("Material atualizado:", target.name)
    else:
        mat = bpy.data.materials.new(MAT_NAME)
        setup_material(mat, image)
        for obj in bpy.data.objects:
            if obj.type == "MESH":
                obj.data.materials.clear()
                obj.data.materials.append(mat)
        print("Material criado e atribuido:", mat.name)

    for obj in bpy.data.objects:
        if obj.type == "MESH":
            generate_planar_uvs(obj)

    os.makedirs(os.path.dirname(OUTPUT_BLEND), exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=OUTPUT_BLEND)
    print("BLEND salvo:", OUTPUT_BLEND)

    if OUTPUT_OBJ:
        if hasattr(bpy.ops.wm, "obj_export"):
            bpy.ops.wm.obj_export(
                filepath=OUTPUT_OBJ,
                export_uv=True,
                export_normals=True,
                export_materials=True,
                path_mode="COPY",   # copia a textura para junto do OBJ
            )
        else:
            bpy.ops.export_scene.obj(
                filepath=OUTPUT_OBJ,
                use_uvs=True,
                use_normals=True,
                use_materials=True,
                path_mode="COPY",
            )
        print("OBJ+MTL exportado:", OUTPUT_OBJ)


if __name__ == "__main__":
    main()
