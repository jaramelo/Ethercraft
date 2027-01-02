"""Compiles the item catalogue: docs/compendio/*.txt -> assets/compendium.tsv.

One line per item, in the order of the Compendium. See docs/COMPENDIO.md.
Refuses items without a source, without a use, or made from themselves.
"""
import json, re, sys, pathlib
sys.stdout.reconfigure(encoding='utf-8')
ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC = ROOT / 'docs' / 'compendio'
FIRST = 2000
CATS = 'MIN LIG MEC ELE FER EXP TRA VES CON MED ARM DEF BIO AGR MAC ENE PRO NAV VEI BAS'.split()
STATION = dict(b=1, a=2, f=3, c=20, s=21, e=22, r=23, u=24, i=25, m=27)
WORDS = dict(fe=540, cu=541, bz=544, coal=530, glass=134, fil=360, res=401, fib=400, pcb=366, coil=362,
             libat=367, bat1=363, chas=370, mot=371, valv=368, spec=372, thf=373, cryf=405, rxn=375, core=376,
             rtg=568, plank=135, fruit=550, mush=551, meat=557, fish=974, honey=931, milk=556, wat=563)
Z = [1,2,3,5,6,9,11,12,13,14,15,16,17,19,20,22,23,24,25,26,27,28,29,30,40,41,42,46,47,50,60,74,76,77,78,79,82,83,90,92,45]
SYM = dict(H=1,He=2,Li=3,B=5,C=6,F=9,Na=11,Mg=12,Al=13,Si=14,P=15,S=16,Cl=17,K=19,Ca=20,Ti=22,V=23,Cr=24,Mn=25,Fe=26,
           Co=27,Ni=28,Cu=29,Zn=30,Zr=40,Nb=41,Mo=42,Pd=46,Ag=47,Sn=50,Nd=60,W=74,Os=76,Ir=77,Pt=78,Au=79,Pb=82,Bi=83,Th=90,U=92)
# Ground is dug by the hundred blocks: three times rarer than written.
COMMON = {'sed', 'ign', 'meta', 'soil', 'tree', 'hot', 'rad', 'dust'}
errors, alias = [], {}

def load():
    names = json.loads((SRC / 'itens.json').read_text(encoding='utf-8'))
    lines = []
    for c in CATS:
        part = (SRC / f'{c.lower()}_.txt').read_text(encoding='utf-8').split('\n')
        part = [l.strip() for l in part if l.strip()]
        assert len(part) == 50, (c, len(part))
        lines += part
    return names, lines

def ref(tok, where):
    if re.fullmatch(r'#?\d+', tok): return int(tok.lstrip('#'))
    m = re.fullmatch(r'([A-Z]{3})(\d+)', tok)
    if m and m[1] in CATS:
        n = CATS.index(m[1]) * 50 + int(m[2]) - 1
        return alias.get(n, FIRST + n)
    if tok in WORDS: return WORDS[tok]
    if tok[:1] == 'e' and tok[1:] in SYM: return 310 + Z.index(SYM[tok[1:]])
    errors.append(f'{where}: "{tok}" desconhecido'); return 0

def pack(text, where, uses):
    out = []
    for t in text.split(','):
        t, _, n = t.partition(':')
        i = ref(t, where); uses.append(i); out.append(f'{i}:{n or 1}')
    return ','.join(out)

def effect(text, where, uses, makes):
    parts = []
    for p in text.split('|'):
        w = p.split()
        for k, t in enumerate(w):
            if '>' in t:
                a, b = t.split('>')
                made = pack(b, where, [])
                took = []
                w[k] = pack(a, where, took) + '>' + made
                uses += took
                makes += [(int(m.split(':')[0]), took) for m in made.split(',')]
            elif t.startswith('ammo='):
                head, c, rest = t[5:].partition(','); w[k] = 'ammo=' + pack(head, where, uses) + c + rest
        for head in ('fuel', 'give', 'sea'):
            if head in w:
                k = w.index(head) + (2 if head == 'fuel' else 1)
                if k < len(w) and (':' in w[k]):
                    got = []; w[k] = pack(w[k], where, got)
                    if head == 'fuel': uses += got
                    else: makes += [(g, []) for g in got]
        parts.append(' '.join(w))
    return '|'.join(parts)

def main():
    names, lines = load()
    for n, l in enumerate(lines):
        if l.startswith('='): alias[n] = int(l[1:])
    rows, uses, makes, recipes, raws = [], [], [], {}, set()
    for n, l in enumerate(lines):
        num, name, cat, k, origin, use = names[n]
        where = f'{cat}-{int(k):03}'
        head, _, eff = l.partition(' > ')
        me = FIRST + n
        row = [where, name, origin.strip(), use.strip()]
        w = head.split()
        if w[0].startswith('='):
            rows.append(row + [w[0], '', '', '']); continue
        e = effect(eff, where, uses, makes) if eff else ''
        if w[0] == 'raw':
            raws.add(me); rows.append(row + [f'raw {w[1]} {int(w[2]) * (3 if w[1] in COMMON else 1)}', '', '', e])
        else:
            m = re.fullmatch(r'([a-z])(\d+)', w[0])
            if not m: errors.append(f'{where}: estação {w[0]}'); continue
            ing = {}
            for t in w[1:]:
                t, _, q = t.partition('*')
                i = ref(t, where); ing[i] = ing.get(i, 0) + int(q or 1)
            if len(ing) > 5: errors.append(f'{where}: ingredientes demais')
            uses += list(ing); recipes[me] = list(ing)
            rows.append(row + [str(STATION[m[1]]), m[2], ' '.join(f'{i}:{q}' for i, q in ing.items()), e])
        if not e and me not in uses: row.append('?')
    used = set(uses)
    for n, r in enumerate(rows):
        if r[4].startswith('='): continue
        if not r[-1] and FIRST + n not in used: errors.append(f'{r[0]} {r[1]}: sem uso')
    got = set(raws)
    while True:
        new = {i for i, need in list(recipes.items()) + makes if i not in got and all(k < FIRST or k in got for k in need)}
        if not new: break
        got |= new
    for i in recipes:
        if i not in got: errors.append(f'{rows[i-FIRST][0]} {rows[i-FIRST][1]}: receita impossível')
    if errors: print('\n'.join(errors)); sys.exit(1)
    text = '\n'.join('\t'.join(r[:8]) for r in rows) + '\n'
    (ROOT / 'assets' / 'compendium.tsv').write_text(text, encoding='utf-8', newline='\n')
    print(len(rows), 'itens;', len(alias), 'já existiam;', len(raws), 'da natureza;', len(recipes), 'receitas;', sum(1 for r in rows if r[7]), 'com efeito próprio')

main()
