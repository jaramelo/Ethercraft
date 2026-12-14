"""
Inventario de um arquivo .blend.
Rode no Blender (Scripting > Run Script, ou blender --background --python ...).
O resultado vai para D:\aether_engine\target\model_inventory.txt e eu leio daqui.
"""

import os
import bpy

BLEND_PATH = r"D:\aether_engine\target\psx_demon.blend"
OUT_PATH   = r"D:\aether_engine\target\model_inventory.txt"

# Palavras-chave para sugerir quais objetos podem ser roupa/acessorio
KEYWORDS = (
    "roupa", "camisa", "calca", "calça", "vestido", "saia", "short", "cueca",
    "sutiã", "suta", "bra", "meia", "sapato", "bota", "luva", "cinto", "capa",
    "manto", "armadura", "armour", "armor", "capacete", "helmet", "chapeu",
    "hat", "mascara", "mask", "oculos", "collar", "colar", "brinco",
    "cloth", "clothes", "shirt", "pants", "dress", "skirt", "boots", "boot",
    "glove", "gloves", "belt", "cape", "jacket", "coat", "shoe", "shoes",
    "sock", "underwear", "panties", "armor", "garment", "outfit", "costume",
)


def ensure_file():
    cur = os.path.normcase(os.path.abspath(bpy.data.filepath or ""))
    tgt = os.path.normcase(os.path.abspath(BLEND_PATH))
    if cur != tgt:
        bpy.ops.wm.open_mainfile(filepath=BLEND_PATH)


def obj_collections(obj):
    return ", ".join(c.name for c in obj.users_collection) or "(sem colecao)"


def main():
    ensure_file()
    lines = []
    add = lines.append

    add("=== BLEND ===")
    add("arquivo: %s" % bpy.data.filepath)
    add("cena: %s" % (bpy.context.scene.name if bpy.context.scene else "?"))
    add("")

    add("=== COLOCOES ===")
    def walk(col, depth=0):
        add("%s%s [%s]" % ("  " * depth, col.name, "hide" if col.hide_viewport else "visivel"))
        for child in col.children:
            walk(child, depth + 1)
    walk(bpy.context.scene.collection)
    add("")

    add("=== OBJETOS ===")
    add("formato: nome | tipo | colecoes | parent | verts | mods | materiais | visivel|render")
    for obj in bpy.data.objects:
        mods = ",".join(m.name + ":" + m.type for m in obj.modifiers) or "-"
        mats = ",".join(s.material.name if s.material else "(vazio)" for s in obj.material_slots) or "-"
        verts = len(obj.data.vertices) if obj.type == "MESH" else 0
        parent = obj.parent.name if obj.parent else "-"
        add("%s | %s | %s | %s | %d | %s | %s | %s|%s" % (
            obj.name, obj.type, obj_collections(obj), parent, verts, mods, mats,
            "V" if not obj.hide_viewport else "H",
            "V" if not obj.hide_render else "H",
        ))
    add("")

    add("=== CANDIDATOS A ROUPA/ACESSORIO ===")
    found = []
    for obj in bpy.data.objects:
        label = (obj.name + " " + " ".join(s.material.name for s in obj.material_slots if s.material)).lower()
        if any(k in label for k in KEYWORDS):
            found.append(obj.name)
    add(", ".join(found) if found else "(nenhum por nome — pode ser roupa embutida no mesmo mesh)")
    add("")

    add("=== MATERIAIS ===")
    for mat in bpy.data.materials:
        imgs = []
        if mat.use_nodes:
            for n in mat.node_tree.nodes:
                if n.type == "TEX_IMAGE" and n.image:
                    imgs.append(n.image.name + " -> " + n.image.filepath)
        add("%s | imagens: %s" % (mat.name, ", ".join(imgs) if imgs else "-"))
    add("")

    add("=== IMAGENS ===")
    for img in bpy.data.images:
        add("%s | %s | %dx%d" % (img.name, img.filepath, img.size[0], img.size[1]))

    os.makedirs(os.path.dirname(OUT_PATH), exist_ok=True)
    with open(OUT_PATH, "w", encoding="utf-8") as f:
        f.write("\n".join(lines))

    print("Inventario escrito em:", OUT_PATH)
    print("Objetos:", len(bpy.data.objects))


if __name__ == "__main__":
    main()
