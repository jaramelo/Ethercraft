# -*- coding: utf-8 -*-
"""Remove testes do sintetizador procedural antigo de blocks_textures.rs.

A producao usa blocks_pixel + pixel32; render_layer/shade ficaram so nos
testes. Mantem um teste de determinismo pela via real (build_layers).
"""
import io
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PATH = os.path.join(ROOT, "src", "rendering", "blocks_textures.rs")


def remove_block(text, start, end):
    s = text.index(start)
    e = text.index(end, s)
    return text[:s] + text[e:]


def main():
    text = io.open(PATH, encoding="utf-8").read()
    text = remove_block(
        text,
        "    #[test]\n    fn torus_noise_is_continuous_across_the_wrap()",
        "    /// Pilar 2 da direção de arte",
    )
    text = remove_block(
        text,
        "    /// Pilar 2 da direção de arte",
        "    #[test]\n    fn legacy_and_catalog_ids_have_distinct_layers()",
    )
    old = (
        "    #[test]\n"
        "    fn noise_is_periodic_deterministic() {\n"
        "        let a = render_layer(TextureStyle::BasaltRock, 1, 0x184);\n"
        "        let b = render_layer(TextureStyle::BasaltRock, 1, 0x184);\n"
        "        assert_eq!(a, b, \"same inputs → same layer\");\n"
        "        let c = render_layer(TextureStyle::BasaltRock, 1, 0x185);\n"
        "        assert_ne!(a, c, \"the seed perturbs the pattern\");\n"
        "    }\n"
    )
    new = (
        "    #[test]\n"
        "    fn production_layers_are_deterministic() {\n"
        "        let registry = DynamicBlockRegistry::load_default();\n"
        "        let a = build_layers(&registry);\n"
        "        let b = build_layers(&registry);\n"
        "        assert_eq!(a, b, \"same registry → same layers\");\n"
        "    }\n"
    )
    if old not in text:
        print("teste de determinismo nao encontrado")
        return 1
    text = text.replace(old, new)
    io.open(PATH, "w", encoding="utf-8", newline="\n").write(text)
    print("ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
