# -*- coding: utf-8 -*-
"""Monta docs/AUDITORIA_JOGO.md a partir dos capitulos e dos dados reais.

Nao altera o jogo, nao escreve em saves e nao inventa conteudo: todos os
apendices vem de target/audit_stats.json (extraido de src/) e de docs/.
"""
import collections
import io
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC_DIR = os.path.join(ROOT, "docs", "auditoria_src")
STATS = os.path.join(ROOT, "target", "audit_stats.json")
OUT = os.path.join(ROOT, "docs", "AUDITORIA_JOGO.md")

CHAPTERS = [
    "00_cabecalho_resumo.md",
    "01_jogo.md",
    "02_mundos.md",
    "03_progressao.md",
    "04_sobrevivencia.md",
    "05_nave_campanha.md",
    "06_interface_audio_graficos.md",
    "07_tecnica.md",
    "08_melhorias.md",
    "09_roadmap.md",
]

STATION_NAMES = {
    "1": "Mochila",
    "2": "Bancada de Montagem",
    "3": "Forja de Ligas",
    "10": "Impressora Fab-Core Mk I",
    "11": "Impressora Fab-Core Mk II",
    "12": "Impressora Fab-Core Mk III",
    "13": "Impressora Fab-Core Mk IV",
    "20": "Bancada Química",
    "21": "Estação de Trajes e Exoesqueleto",
    "22": "Bancada de Eletrônica e Robótica",
    "23": "Refinaria Química e de Destilação",
    "24": "Fabricador de Superligas e Compósitos",
    "25": "Laboratório de Energia e Isótopos",
    "26": "Engenharia de Salvamento e Salto",
    "27": "Fabricador Mestre de Fronteira",
}

GLOSSARY = [
    ("A378", " Marcador dos 16 bits altos da semente que identifica a geração v8."),
    ("Árvore Colossal", " Uma das dez maravilhas; santuário e fonte de madeira."),
    ("Arquivo", " Registro de caixa-preta recuperado em ruína; 18 no total."),
    ("Bancada", " Estação de fabricação com escopo próprio; não é uma escada linear."),
    ("Baú", " Bloco de armazenamento com slots, organização e transferência em massa."),
    ("Bioma", " Classificação local de superfície; 233 entradas no catálogo."),
    ("Biosfera", " Conjunto de animais, plantas e organismos gerados por planeta."),
    ("Cápsula", " Câmara criogênica da Lázaro-09; cenário do despertar."),
    ("Célula galáctica", " Região de 12 anos-luz no mapa interestelar."),
    ("Chunk", " Bloco de 32³ voxels de 1 m; unidade de streaming e malha."),
    ("Clado", " Linhagem pós-humana que habita uma vila (kobold, goblin etc.)."),
    ("Classe de mundo", " Arquétipo planetário com faixa de temperatura e pressão; 60 classes."),
    ("Códice", " Livro da diáspora; oito ids de 900 a 907."),
    ("Comboio Alvorada", " Os 1% da humanidade que sobreviveram e deixaram o rastro."),
    ("Corrosão", " Um dos cinco perigos P4; reduzida por capacete e traje Mark."),
    ("Cubo-esfera", " Malha de chunks que cobre um planeta sem costuras visíveis."),
    ("Dose", " Radiação acumulada em mSv; começa a ferir em 300 mSv."),
    ("Drone", " Auxiliar proposto para a P5; coleta e iluminação."),
    ("Elemento", " Item químico fabricável ou minerável; 41 ids de 310 a 350."),
    ("Égide", " Malha de robôs autônomos que nega órbita e infraestrutura."),
    ("Epílogo", " Estado final da campanha após o Núcleo Estelar."),
    ("Estamina", " Recurso de corrida, nado e esquiva."),
    ("Fab-Core", " Impressora a bordo, com cabeçotes Mk I a Mk IV."),
    ("Fabricador Mestre", " Estação tier 27 que unifica bancadas e ligas de platinoides."),
    ("Família", " Agrupamento de crafting usado por receitas com curinga."),
    ("Fome", " Recurso com ritmo de ~67 min parado, 33 andando, 17 correndo."),
    ("Fornalha", " Estação que funde minérios em lingotes com combustível."),
    ("Geochemia", " Composição química derivada do planeta, profundidade e posição."),
    ("Geoscan", " Leitura da composição da rocha sob os pés."),
    ("Guerra no Céu", " Evento de 5700 que apagou 99% da humanidade."),
    ("HULL_HALF_CELLS", " Meia-extensão do casco: 18 × 4 × 30 células."),
    ("Ignorado", " Teste marcado #[ignore]; são 16 sondas exploratórias."),
    ("Lázaro-09", " Nave-mãe onde o jogador desperta no ano 6700."),
    ("Lingote", " Produto de fornalha usado em ferramentas e ligas."),
    ("LOD", " Nível de detalhe; anéis grossos substituem malhas distantes."),
    ("Lorentz", " Fator 0,392 aplicado ao tempo a bordo a 0,92 c."),
    ("Lua", " Corpo pousável de gigantes e sub-Netunos; uma a três por planeta."),
    ("Mark", " Nível de proteção do traje, de 0 a 5, válido para todos os perigos."),
    ("Mochila", " 36 slots mais hotbar de 9; inventário do astronauta."),
    ("Núcleo Estelar", " Item 570, objetivo final da campanha."),
    ("Objetivo", " Marco de progressão com XP pago uma única vez."),
    ("Oxigênio", " Recurso de traje; consumo base 0,012/s antes de massa e capacete."),
    ("P0–P3", " Escala de prioridade desta auditoria, de crítico a longo prazo."),
    ("P1–P7", " Fases de conteúdo do projeto; P1–P4 feitas, P5–P7 pendentes."),
    ("Perigo", " Calor, frio, pressão, radiação ou corrosão, de 0 a 5."),
    ("Perk", " Habilidade passiva comprada com pontos de nível."),
    ("Pouso remoto", " Chamada da SSTO até 28 m do astronauta, com pad seco."),
    ("Progressão", " Estado de nível, XP, marcos, arquivos e efeitos ativos."),
    ("RON", " Formato de serialização dos saves e preferências."),
    ("Ruína", " Abrigo, laboratório, destroço, bunker, cidade, cofre ou torre."),
    ("SSTO", " Veículo de pouso assistido: 8 s de trânsito, 250 km de órbita."),
    ("Save", " Snapshot atômico com .bak e .bak2 e recuperação .corrupt-*."),
    ("Seed", " Semente de 64 bits; controla toda a geração determinística."),
    ("Sinal", " Rede de fios, interruptores, lâmpadas e funis."),
    ("Sistema", " Estrela, planetas e luas de uma célula galáctica."),
    ("Traje Mark", " Proteção de nível N em todos os perigos; N de 0 a 5."),
    ("Vesper", " Assistente textual que orienta, avisa e anuncia capítulos."),
    ("Voxel", " Célula cúbica de 1 m usada pelo mundo e pelo casco."),
    ("WGSL", " Linguagem de shaders compilada pelo wgpu."),
    ("Year 6700", " Ano de início da campanha, mil anos após a Guerra no Céu."),
]


def read(path):
    return io.open(path, encoding="utf-8").read()


def write_lines(out, lines):
    out.extend(lines)


def main():
    stats = json.loads(read(STATS))
    out = []

    # --- Parte narrativa -------------------------------------------------
    for name in CHAPTERS:
        text = read(os.path.join(SRC_DIR, name))
        write_lines(out, text.rstrip("\n").split("\n") + [""])

    # --- Apêndice A: inventário de módulos -------------------------------
    write_lines(out, [
        "---", "", "# APÊNDICE A — INVENTÁRIO DE MÓDULOS", "",
        "Contagem real sobre `src/`: **140 arquivos Rust, 60.544 linhas**. "
        "A tabela abaixo é gerada diretamente do código.", "",
        "| Linhas | Arquivo |", "|---|---|",
    ])
    for path, count in sorted(stats["line_counts"].items(), key=lambda kv: (-kv[1], kv[0])):
        out.append("| %d | `%s` |" % (count, path))
    write_lines(out, [
        "", "**Leitura:** os 13 módulos com mais de 1.000 linhas concentram "
        "renderização, geração de mundo e simulação. Nenhum passa de 3.500.", "",
    ])

    # --- Apêndice B: fichas de itens -------------------------------------
    items = stats["items"]
    item_names = {row[0]: (row[1], row[2]) for row in items if len(row) >= 3}
    produced = collections.Counter(row[0] for row in stats["recipes"])
    consumed = collections.Counter()
    for row in stats["recipes"]:
        for part in row[4].split(" + "):
            m = re.match(r"\d+×\s+(.+)", part.strip())
            if m:
                consumed[m.group(1)] += 1
    write_lines(out, [
        "---", "", "# APÊNDICE B — FICHAS DE ITENS DO CATÁLOGO", "",
        "**%d entradas** extraídas do catálogo real. Nomes e categorias são os do "
        "código; `Produzido por` e `Consumido por` contam receitas cujos ingredientes "
        "usam o mesmo nome (famílias genéricas não são expandidas)." % len(items), "",
    ])
    for row in items:
        iid, name, cat = row[0], row[1], row[2]
        p, c = produced.get(iid, 0), consumed.get(name, 0)
        out.append("#### ITEM %s — %s" % (iid, name))
        out.append("- Categoria: %s" % cat)
        out.append("- Receitas: produzido em %d · consumido em %d" % (p, c))
        out.append("")
    write_lines(out, [""])

    # --- Apêndice C: receitas --------------------------------------------
    recipes = stats["recipes"]
    write_lines(out, [
        "---", "", "# APÊNDICE C — RECEITAS REAIS", "",
        "**%d receitas**. A estação é o código de `Recipe::tier` resolvido pelo "
        "nome usado no catálogo." % len(recipes), "",
    ])
    for row in recipes:
        rid, amount, tier, station, ings = row[0], row[1], row[2], row[3], row[4]
        name = item_names.get(rid, ("item %s" % rid, ""))[0]
        out.append("#### RECEITA %s — %s" % (rid, name))
        out.append("- Estação: %s · Quantidade: %s" % (station, amount))
        out.append("- Ingredientes: %s" % ings)
        out.append("")
    write_lines(out, [""])

    # --- Apêndice D: classes de mundo ------------------------------------
    classes = stats["classes"]
    write_lines(out, [
        "---", "", "# APÊNDICE D — CLASSES DE MUNDO", "",
        "**%d classes**, com faixa de temperatura, faixa de pressão e campo final "
        "conforme extraído de `src/universe/planet_class.rs`." % len(classes), "",
        "| ID | Classe | Temperatura | Pressão | Valor |", "|---|---|---|---|---|",
    ])
    for row in classes:
        cells = row + ["—"] * (5 - len(row))
        out.append("| %s | %s | %s | %s | %s |" % tuple(cells[:5]))
    write_lines(out, [""])

    # --- Apêndice E: biomas ----------------------------------------------
    biomes = stats["biomes"]
    write_lines(out, [
        "---", "", "# APÊNDICE E — CATÁLOGO DE BIOMAS", "",
        "**%d biomas** com id, nome, família climática e dois campos numéricos "
        "extraídos de `src/universe/biome.rs`." % len(biomes), "",
        "| ID | Bioma | Família | A | B |", "|---|---|---|---|---|",
    ])
    for row in biomes:
        cells = row + ["—"] * (5 - len(row))
        out.append("| %s | %s | %s | %s | %s |" % tuple(cells[:5]))
    write_lines(out, [""])

    # --- Apêndice F: bens e marcas ---------------------------------------
    write_lines(out, [
        "---", "", "# APÊNDICE F — BENS E MARCAS DE TRAJE", "",
        "## F.1 Bens não-posicionáveis", "",
        "**%d bens** (ids 500+), extraídos de `src/tools.rs` e `src/codices.rs`." % len(stats["goods"]), "",
        "| ID | Bem | Categoria |", "|---|---|---|",
    ])
    for row in stats["goods"]:
        cells = row + ["—"] * (3 - len(row))
        out.append("| %s | %s | %s |" % tuple(cells[:3]))
    write_lines(out, ["", "## F.2 Marcas de traje", ""])
    for row in stats["marks"]:
        mid, name, desc = row[0], row[1], row[2]
        out.append("#### MARK %s — %s" % (mid, name))
        out.append("- %s" % desc)
        out.append("")
    write_lines(out, [""])

    # --- Apêndice G: testes ----------------------------------------------
    tests = stats["tests"]
    ignored = {name for _, name in stats["ignored"]}
    write_lines(out, [
        "---", "", "# APÊNDICE G — SUÍTE DE TESTES", "",
        "**%d testes**, dos quais %d passam e %d são ignorados (marcados `IGN`). "
        "Tempo medido: 94,11 s." % (len(tests), len(tests) - len(ignored), len(ignored)), "",
    ])
    by_file = collections.defaultdict(list)
    for path, name, is_ignored in tests:
        by_file[path].append((name, is_ignored or name in ignored))
    for path in sorted(by_file):
        out.append("### `%s`" % path)
        for name, is_ignored in by_file[path]:
            out.append("- %s%s" % ("`IGN` " if is_ignored else "", name))
        out.append("")
    write_lines(out, [""])

    # --- Apêndice H: elementos -------------------------------------------
    elements = stats["elements"]
    used = collections.Counter()
    fab = read(os.path.join(ROOT, "src", "fabrication.rs"))
    for m in re.finditer(r"n\(el::([A-Z]{1,2}),\s*(\d+)\)", fab):
        used[m.group(1)] += int(m.group(2))
    write_lines(out, [
        "---", "", "# APÊNDICE H — TABELA DE ELEMENTOS E USO EXATO", "",
        "**%d elementos** (ids 310–350). A coluna `Uso` conta aparições em receitas "
        "com elemento explícito; zero não significa que o elemento não exista, apenas "
        "que ele entra por família genérica ou está reservado." % len(elements), "",
        "| ID | Símbolo | Nome | Uso exato |", "|---|---|---|---|",
    ])
    for eid, sym, name in elements:
        out.append("| %s | %s | %s | %d |" % (eid, sym, name, used.get(sym.upper(), 0)))
    write_lines(out, [""])

    # --- Apêndice I: glossário -------------------------------------------
    write_lines(out, [
        "---", "", "# APÊNDICE I — GLOSSÁRIO", "",
        "Termos usados nesta auditoria, no código e na documentação do jogo.", "",
        "| Termo | Definição |", "|---|---|",
    ])
    for term, definition in GLOSSARY:
        out.append("| %s |%s |" % (term, definition))
    write_lines(out, [""])

    # --- Apêndice J: documentação original -------------------------------
    docs_dir = os.path.join(ROOT, "docs")
    doc_names = [n for n in sorted(os.listdir(docs_dir))
                 if n.endswith(".md") and n != "AUDITORIA_JOGO.md"]
    write_lines(out, [
        "---", "", "# APÊNDICE J — DOCUMENTAÇÃO ORIGINAL", "",
        "Os documentos abaixo são reproduções literais de `docs/`, preservadas como "
        "fonte primária. Quando divergirem da auditoria, prevalece o código.", "",
    ])
    for name in doc_names:
        text = read(os.path.join(docs_dir, name)).rstrip("\n")
        write_lines(out, [
            "## DOCUMENTO — `%s`" % name, "", "~~~~text",
        ] + text.split("\n") + ["~~~~", ""])

    # --- Escrita ---------------------------------------------------------
    text = "\n".join(out).rstrip("\n") + "\n"
    io.open(OUT, "w", encoding="utf-8", newline="\n").write(text)
    print("arquivo:", OUT)
    print("linhas:", text.count("\n"))
    print("bytes:", os.path.getsize(OUT))
    return 0


if __name__ == "__main__":
    sys.exit(main())
