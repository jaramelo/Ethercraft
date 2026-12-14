# -*- coding: utf-8 -*-
"""Uso dos 41 elementos nas receitas e comparacao com o catalogo."""
import io
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "src")


def read(path):
    return io.open(path, encoding="utf-8").read()


def main():
    stats = json.loads(read(os.path.join(ROOT, "target", "audit_stats.json")))
    names = {}
    for item in stats["items"]:
        if len(item) >= 3 and item[2] == "Elementos":
            names[item[0]] = item[1]
    # simbolo -> id pelo dump (nome "Ferro (Fe)")
    sym_to_id = {}
    for iid, name in names.items():
        m = re.search(r"\(([A-Za-z]{1,2})\)", name)
        if m:
            sym_to_id[m.group(1)] = iid
    fab = read(os.path.join(SRC, "fabrication.rs"))
    used = {}
    for m in re.finditer(r"n\(el::([A-Z]{1,2}),\s*(\d+)\)", fab):
        used[m.group(1)] = used.get(m.group(1), 0) + int(m.group(2))
    print("elementos no catalogo:", len(names))
    print("elementos com uso exato:", len(used))
    print("sem uso exato:", len(sym_to_id) - len(used))
    for sym, iid in sorted(sym_to_id.items(), key=lambda kv: int(kv[1])):
        mark = used.get(sym.upper(), 0)
        print(f"{iid:>3} {sym:>2} {names[iid]:<28} {mark if mark else '--'}")
    print("\nreceitas com familia generica:")
    for fam, count in stats["recipe_families"].items():
        print(f"  {fam}: {count}")


if __name__ == "__main__":
    sys.exit(main())



