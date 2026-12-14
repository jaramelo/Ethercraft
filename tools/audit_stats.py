# -*- coding: utf-8 -*-
"""Coleta numeros reais do projeto para a auditoria (nao altera o jogo)."""
import collections
import io
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "src")
DOCS = os.path.join(ROOT, "docs")


def read(path):
    return io.open(path, encoding="utf-8").read()


def rust_files():
    out = []
    for base, _, names in os.walk(SRC):
        for name in names:
            if name.endswith(".rs"):
                out.append(os.path.join(base, name))
    return sorted(out)


def main():
    files = rust_files()
    line_counts = {}
    total = 0
    tests = []
    ignored = []
    for path in files:
        text = read(path)
        rel = os.path.relpath(path, ROOT).replace("\\", "/")
        n = text.count("\n") + 1
        line_counts[rel] = n
        total += n
        for m in re.finditer(r"#\[test\]\s*(?:#\[ignore\])?\s*fn\s+(\w+)", text):
            tests.append((rel, m.group(1), "#[ignore]" in m.group(0)))
    # second pass for ignored probes (attribute may be separated)
    for path in files:
        text = read(path)
        rel = os.path.relpath(path, ROOT).replace("\\", "/")
        for m in re.finditer(r"#\[ignore\][^\n]*\n\s*fn\s+(\w+)", text):
            ignored.append((rel, m.group(1)))

    fab = read(os.path.join(SRC, "fabrication.rs"))
    elements = re.findall(r"^\s*\((\d+),\s*\"([A-Za-z]+)\",\s*\"([^\"]+)\"", fab, re.M)
    symbols = collections.Counter(re.findall(r"el::([A-Z][a-z]?)", fab))
    families = collections.Counter(re.findall(r"any_of\(Family::(\w+)", fab))

    dump = os.path.join(ROOT, "target", "audit_dump.txt")
    items = []
    recipes = []
    classes = []
    biomes = []
    goods = []
    marks = []
    if os.path.exists(dump):
        for line in read(dump).splitlines():
            parts = line.split("\t")
            if parts[0] == "ITEM":
                items.append(parts[1:])
            elif parts[0] == "RECIPE":
                recipes.append(parts[1:])
            elif parts[0] == "CLASS":
                classes.append(parts[1:])
            elif parts[0] == "BIOME":
                biomes.append(parts[1:])
            elif parts[0] == "GOOD":
                goods.append(parts[1:])
            elif parts[0] == "MARK":
                marks.append(parts[1:])

    docs = {}
    for name in sorted(os.listdir(DOCS)):
        if name.endswith(".md"):
            docs[name] = read(os.path.join(DOCS, name)).count("\n") + 1

    cargo = read(os.path.join(ROOT, "Cargo.toml"))
    stats = {
        "files": len(files),
        "rust_lines": total,
        "line_counts": line_counts,
        "tests": tests,
        "ignored": ignored,
        "elements": elements,
        "element_symbols_used": symbols,
        "recipe_families": families,
        "items": items,
        "recipes": recipes,
        "classes": classes,
        "biomes": biomes,
        "goods": goods,
        "marks": marks,
        "docs": docs,
        "cargo": cargo,
    }
    out = os.path.join(ROOT, "target", "audit_stats.json")
    io.open(out, "w", encoding="utf-8").write(json.dumps(stats, ensure_ascii=False, indent=1))
    print("arquivos", len(files), "linhas", total, "testes", len(tests), "ignorados", len(ignored))
    print("itens", len(items), "receitas", len(recipes), "classes", len(classes), "biomas", len(biomes))
    print("elementos", len(elements), "simbolos usados", len(symbols))
    print("json", out)


if __name__ == "__main__":
    sys.exit(main())
