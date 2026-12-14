# -*- coding: utf-8 -*-
"""Analise do grafo de itens/receitas para a auditoria."""
import collections
import io
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def read(path):
    return io.open(path, encoding="utf-8").read()


def main():
    stats = json.loads(read(os.path.join(ROOT, "target", "audit_stats.json")))
    items = {i[0]: (i[1], i[2]) for i in stats["items"]}
    by_name = {}
    for iid, (name, cat) in items.items():
        by_name.setdefault(name, []).append(iid)

    recipes = []
    for row in stats["recipes"]:
        rid, amount, tier, station, ings = row
        parsed = []
        for part in ings.split(" + "):
            m = re.match(r"(\d+)×\s+(.+)", part)
            if not m:
                parsed.append((0, part))
                continue
            count, name = int(m.group(1)), m.group(2)
            # remove family qualifiers
            name = re.sub(r"\s*\((?:dureza|fusão)[^)]*\)", "", name).strip()
            ids = by_name.get(name)
            parsed.append((count, name, ids[0] if ids else None))
        recipes.append(
            {
                "id": rid,
                "amount": int(amount),
                "tier": int(tier),
                "station": station,
                "text": ings,
                "ingredients": parsed,
            }
        )

    produced = collections.Counter(r["id"] for r in recipes)
    used = collections.Counter()
    used_by = collections.defaultdict(list)
    for r in recipes:
        for ing in r["ingredients"]:
            if len(ing) == 3 and ing[2]:
                used[ing[2]] += ing[0]
                used_by[ing[2]].append(r["id"])

    cats = collections.Counter(cat for _, (_, cat) in items.items())
    no_recipe = [(i, n, c) for i, (n, c) in items.items() if i not in produced]
    no_recipe_cats = collections.Counter(c for _, _, c in no_recipe)
    orphan = [(i, n, c) for i, n, c in no_recipe if i not in used]
    orphan_cats = collections.Counter(c for _, _, c in orphan)

    print("itens", len(items), "receitas", len(recipes), "resultados distintos", len(produced))
    print("\npor categoria:")
    for c, n in cats.most_common():
        print(f"  {n:>3} {c}")
    print("\nsem receita:", len(no_recipe))
    for c, n in no_recipe_cats.most_common():
        print(f"  {n:>3} {c}")
    print("\nsem receita e sem uso exato:", len(orphan))
    for c, n in orphan_cats.most_common():
        print(f"  {n:>3} {c}")
    print("\nmais usados como ingrediente exato:")
    for iid, n in used.most_common(20):
        print(f"  {n:>3}x {iid} {items[iid][0]}")
    print("\nreceitas por estacao:")
    for s, n in collections.Counter(r["station"] for r in recipes).most_common():
        print(f"  {n:>3} {s}")
    print("\nresultados com mais de uma receita:")
    for iid, n in produced.items():
        if n > 1:
            print(f"  {n} {iid} {items[iid][0]}")
    print("\nreceitas com ingrediente nao resolvido:")
    for r in recipes:
        for ing in r["ingredients"]:
            if len(ing) == 3 and ing[2] is None and "×" in r["text"]:
                pass
    # lista de itens sem receita, por categoria, para o apendice
    out = {
        "orphans": [[i, n, c] for i, n, c in orphan],
        "no_recipe": [[i, n, c] for i, n, c in no_recipe],
        "used": {k: v for k, v in used.items()},
        "used_by": {k: v for k, v in used_by.items()},
    }
    io.open(os.path.join(ROOT, "target", "audit_graph.json"), "w", encoding="utf-8").write(
        json.dumps(out, ensure_ascii=False, indent=1)
    )


if __name__ == "__main__":
    sys.exit(main())
