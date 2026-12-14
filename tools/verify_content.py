# -*- coding: utf-8 -*-
"""Verificacao estatica de cobertura: 60 classes de planeta e 10 maravilhas.

Nao executa o jogo: le o codigo-fonte e compara as tabelas com os pontos
onde o conteudo pode ser sorteado.
"""
import io
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def read(rel):
    return io.open(os.path.join(ROOT, rel), encoding="utf-8").read()


def block_after(text, marker):
    """Trecho do marcador ate o fecha-chaves correspondente (balanceado)."""
    start = text.index(marker)
    depth = 0
    for i in range(start, len(text)):
        if text[i] == "{":
            depth += 1
        elif text[i] == "}":
            depth -= 1
            if depth == 0:
                return text[start : i + 1]
    raise ValueError("bloco nao fechado: " + marker)


def main():
    pc = read("src/universe/planet_class.rs")
    table = pc[pc.index("pub static CLASSES") :]
    table = table[: table.index("\n];")]
    classes = {}
    for m in re.finditer(r'\bc\(\s*(\d+),\s*"([^"]+)"', table):
        classes[int(m.group(1))] = m.group(2)
    declared = int(re.search(r"CLASSES: \[PlanetClass; (\d+)\]", pc).group(1))

    fv = read("src/universe/formation_v8.rs")
    cand = block_after(fv, "pub fn candidates(")
    lists = {}
    for m in re.finditer(r"Regime::(\w+)\s*=>\s*&\[([^\]]*)\]", cand, re.S):
        ids = [int(x) for x in re.findall(r"\d+", m.group(2))]
        lists[m.group(1)] = ids

    listed = set()
    for ids in lists.values():
        listed.update(ids)

    print("CLASSES declaradas:", declared)
    print("CLASSES encontradas na tabela:", len(classes))
    print("ids unicos:", len(set(classes)) == len(classes))
    print("regimes com lista:", len(lists), sorted(lists))
    print("classes citadas em algum regime:", len(listed))
    print("classes ausentes dos regimes:", sorted(set(classes) - listed))
    print("ids citados sem classe:", sorted(listed - set(classes)))
    for name, ids in lists.items():
        print("  %-10s %2d classes" % (name, len(ids)))

    # Maravilhas
    w = read("src/universe/wonders.rs")
    enum = block_after(w, "pub enum WonderKind")
    variants = re.findall(r"^\s{4}(\w+),", enum, re.M)
    kind_for = block_after(w, "pub fn kind_for(")
    used = [v for v in variants if "WonderKind::" + v in kind_for]
    print()
    print("WonderKind variantes:", len(variants), variants)
    print("citadas em kind_for:", len(used), used)
    print("nao sorteadas por kind_for:", sorted(set(variants) - set(used)))
    print("colossal tree condicionada a lush:", "lush && site_seed % 5 == 0" in kind_for)
    print("fairy so em lush:", "if lush" in kind_for)
    return 0


if __name__ == "__main__":
    sys.exit(main())
