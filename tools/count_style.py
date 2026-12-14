# -*- coding: utf-8 -*-
"""Conta padroes de estilo (struct/enum/trait/impl) no codigo Rust."""
import collections
import glob
import io
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
files = glob.glob(os.path.join(ROOT, "src", "**", "*.rs"), recursive=True)
counts = collections.Counter()
trait_names = []
impl_targets = collections.Counter()
struct_names = []
for path in files:
    text = io.open(path, encoding="utf-8").read()
    for m in re.finditer(r"\b(struct|enum|trait)\s+([A-Z]\w*)", text):
        counts[m.group(1)] += 1
        if m.group(1) == "trait":
            trait_names.append((os.path.relpath(path, ROOT), m.group(2)))
        else:
            struct_names.append(m.group(2))
    for m in re.finditer(r"impl(?:<[^>]*>)?\s+([A-Z]\w*)", text):
        counts["impl"] += 1
        impl_targets[m.group(1)] += 1
print("arquivos:", len(files))
print(dict(counts))
print("\ntipos impl mais frequentes:")
for name, n in impl_targets.most_common(12):
    print(" ", n, name)
print("\ntraits declarados:", trait_names[:30])
print("\nstrutas/enums de exemplo:", struct_names[:30])
