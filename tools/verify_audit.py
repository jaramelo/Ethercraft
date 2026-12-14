# -*- coding: utf-8 -*-
"""Valida o arquivo final da auditoria (UTF-8, tamanho, seções e dados)."""
import io
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PATH = os.path.join(ROOT, "docs", "AUDITORIA_JOGO.md")


def main():
    raw = open(PATH, "rb").read()
    text = raw.decode("utf-8")
    lines = text.splitlines()
    print("bytes:", len(raw))
    print("linhas:", len(lines))
    print("utf-8: ok")
    print("h1:", [x for x in lines if x.startswith("# ")])
    print("0,5 m em:", [i + 1 for i, x in enumerate(lines) if "0,5 m" in x][:12])
    print("10 chunks em:", [i + 1 for i, x in enumerate(lines) if "10 chunks" in x][:12])
    print("M01:", any("M01 —" in x for x in lines), "M70:", any("M70 —" in x for x in lines))
    print("fichas ITEM:", sum(1 for x in lines if x.startswith("#### ITEM ")))
    print("fichas RECEITA:", sum(1 for x in lines if x.startswith("#### RECEITA ")))
    print("fichas MARK:", sum(1 for x in lines if x.startswith("#### MARK ")))
    print("documentos originais:", sum(1 for x in lines if x.startswith("## DOCUMENTO —")))
    print("primeira linha:", lines[0][:90])
    print("ultima linha:", lines[-1][:90])
    return 0


if __name__ == "__main__":
    sys.exit(main())
