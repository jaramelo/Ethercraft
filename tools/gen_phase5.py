# -*- coding: utf-8 -*-
"""Gera tools/wonders_phase5.py com as maravilhas que faltam (ids 1..700 menos
as 275 ja catalogadas). Deterministico: mesma semente, mesmo resultado.

Cada id novo ganha nome unico em portugues, um dos 24 arquétipos existentes,
materiais das tabelas do proprio jogo e familias/requisitos que a validacao
do catalogo aceita. As entradas da fase 5 sao V10-only: o filtro fica no
catalogo Rust (campo v10_only), para a V9 continuar byte a byte igual.
"""
import io
import os
import random
import re

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RON = os.path.join(ROOT, "assets", "wonders", "maravilhas.ron")
OUT = os.path.join(ROOT, "tools", "wonders_phase5.py")

ARID = ["HyperAridWorld", "TidalLockedWorld"]
ROCKY = ["HyperAridWorld", "TidalLockedWorld", "MetallicWorld", "RadiationWorld", "ExoticBiosphere", "OceanIceWorld"]
LIFE = ["ExoticBiosphere", "HyperAridWorld", "TidalLockedWorld", "OceanIceWorld"]
VOLC = ["VolcanicWorld"]
COLD = ["CryoVolatileWorld", "OceanIceWorld"]
ACID = ["DenseAtmosphereWorld"]
HC = ["HydrocarbonWorld"]
ANY = ["Any"]

# shape -> (familias possiveis, materiais principais, materiais de destaque,
#            tamanho min/max, liquidos possiveis)
SHAPES = {
    "Arch": ([ARID, ROCKY, VOLC, COLD], [282, 278, 1, 24, 284, 290, 291, 130], [288, 279, 184, 133, 294], (50, 170), [0]),
    "Spire": ([ARID, ROCKY, VOLC, COLD], [282, 278, 1, 24, 289, 184, 292, 130, 824], [1, 279, 825, 292, 131], (30, 110), [0]),
    "Crater": ([LIFE, VOLC, COLD, HC, ACID, ANY], [278, 1, 23, 24, 284, 286, 292, 824], [1, 24, 824, 296, 184, 21], (50, 160), [270, 271, 273, 274, 275, 277]),
    "Dome": ([ROCKY, ARID, VOLC, COLD, ANY], [278, 286, 289, 130, 284, 287, 1, 292], [279, 292, 822, 133, 286], (40, 120), [0]),
    "DomeCrater": ([VOLC, ARID, LIFE], [24, 1, 829, 282, 27], [1, 184, 133], (40, 90), [0, 273]),
    "Columns": ([VOLC, ARID, LIFE, COLD], [1, 130, 821, 284, 286, 23, 829], [24, 131, 133, 294, 825], (40, 90), [0]),
    "Geode": ([ROCKY, ARID, VOLC, LIFE, COLD], [284, 287, 288, 28, 824, 130, 285, 291], [294, 295, 296, 802, 825, 297], (26, 60), [0]),
    "PillarField": ([ARID, ROCKY, VOLC], [282, 278, 1, 829, 286], [279, 24, 292], (50, 120), [0]),
    "Mesa": ([ARID, ROCKY, COLD], [282, 278, 288, 1, 289], [279, 286, 292], (60, 140), [0]),
    "Rings": ([ARID, COLD, LIFE], [284, 286, 821, 293, 287], [133, 292, 294], (40, 100), [0, 275]),
    "Terraces": ([LIFE, ARID, VOLC], [284, 821, 287, 130], [133, 294, 802], (50, 110), [270, 275]),
    "Fissure": ([VOLC, ROCKY, COLD], [1, 24, 279, 184], [184, 292, 825], (40, 90), [0, 273]),
    "CrystalBeams": ([ARID, VOLC, ROCKY], [294, 287, 288, 821, 822], [295, 296, 297, 292], (40, 90), [0]),
    "Spheres": ([ARID, VOLC, COLD, LIFE], [286, 291, 299, 130, 284], [287, 292, 294, 131], (30, 80), [0]),
    "Dune": ([ARID, HC], [293, 829, 282, 827], [286, 292, 293], (60, 150), [0]),
    "ColossalTree": ([LIFE], [130, 808, 28], [131, 133, 802], (80, 170), [0]),
    "FungusField": ([LIFE], [28, 130, 821], [802, 131, 133], (35, 90), [0]),
    "Bones": ([ANY, VOLC, ARID], [804, 826, 284], [803, 804, 822], (40, 100), [0]),
    "Reef": ([LIFE, COLD], [284, 821, 291], [133, 28, 802], (35, 80), [270]),
    "PetrifiedFall": ([ARID, VOLC, ROCKY], [282, 278, 284, 821], [288, 292, 133], (40, 90), [0]),
    "VentField": ([VOLC, COLD, ACID, HC], [292, 824, 821, 1], [823, 825, 826, 292], (35, 80), [273, 274, 271, 277]),
    "SpecialLake": ([VOLC, COLD, HC, ACID, ARID], [1, 292, 824, 827, 286], [184, 823, 21, 287], (40, 100), [270, 271, 272, 273, 274, 275, 276, 277]),
    "Penitentes": ([COLD], [824, 825, 23], [825, 293, 826], (40, 90), [0]),
    "LavaTube": ([VOLC], [1, 24, 184], [184, 292], (45, 95), [273]),
    "Meteorite": ([ANY, ROCKY], [822, 299, 297, 184], [299, 828, 292], (35, 80), [0]),
}

MAT_NAME = {
    1: "basalto", 21: "piche", 23: "gelo criogênico", 24: "rocha vulcânica",
    26: "regolito", 27: "escória", 28: "micélio", 130: "casca", 131: "folhagem",
    133: "musgo", 134: "vidro", 184: "obsidiana", 278: "granito", 279: "gnaisse",
    282: "arenito", 284: "calcário", 285: "mármore", 286: "halita", 287: "gipsita",
    288: "riolito", 289: "andesito", 290: "anortosito", 291: "peridotito",
    292: "enxofre", 293: "tolina", 294: "quartzo", 295: "silício púrpura",
    296: "fluorita", 297: "bismuto", 299: "nódulo de manganês", 802: "fungo luminoso",
    803: "carne", 804: "osso", 808: "âmbar", 821: "sínter", 822: "óxido de ferro",
    823: "sulfato", 824: "gelo azul", 825: "geada de nitrogênio", 826: "depósito de pluma",
    827: "areia orgânica", 828: "autunita", 829: "ocre",
}
for extra, mat in [(830, "opala"), (831, "selenita"), (832, "ametista"), (833, "jade"),
                   (834, "lápis-lazúli"), (835, "malaquita"), (836, "crisocola"),
                   (837, "quartzo rosa"), (838, "mica"), (839, "pirita"),
                   (840, "labradorita"), (841, "serpentinito"), (842, "travertino"),
                   (843, "turmalina negra"), (844, "calcita azul"), (845, "celestina"),
                   (846, "jaspe"), (847, "arenito ondulado")]:
    MAT_NAME[extra] = mat

NAME_TEMPLATES = {
    "Arch": ["Arco de {M} sobre {P}", "Ponte Natural de {M}", "Arco {A} de {M}"],
    "Spire": ["Pináculo de {M}", "Pilar de {M} de {P}", "Agulha de {M}"],
    "Crater": ["Cratera de {M} de {P}", "Lago de {M} em {P}", "Caldeira de {M}"],
    "Dome": ["Domo de {M} de {P}", "Monte de {M}", "Colina de {M} de {P}"],
    "DomeCrater": ["Cone de {M} de {P}", "Vulcão de {M}", "Monte fumegante de {M}"],
    "Columns": ["Campo de Colunas de {M}", "Pilares de {M} de {P}", "Floresta de {M}"],
    "Geode": ["Caverna de {M} de {P}", "Gruta de {M}", "Câmara de {M} sob {P}"],
    "PillarField": ["Floresta de Pilares de {M}", "Pináculos de {M} em {P}", "Campo de अगुलhas de {M}"],
    "Mesa": ["Mesa de {M} de {P}", "Planalto de {M}", "Tepui de {M}"],
    "Rings": ["Anéis de {M} de {P}", "Cratera de Líquen em {P}", "Círculos de {M}"],
    "Terraces": ["Terraços de {M} de {P}", "Degraus de {M} com piscinas", "Pamukkale de {M}"],
    "Fissure": ["Fenda de {M} de {P}", "Cânion de {M}", "Garganta de {M}"],
    "CrystalBeams": ["Feixe de Cristais de {M}", "Catedral de {M} em {P}", "Espigões de {M}"],
    "Spheres": ["Campo de Esferas de {M}", "Ovos de {M} em {P}", "Bolhas de {M}"],
    "Dune": ["Duna de {M} de {P}", "Erg de {M}", "Duna estrelada de {M}"],
    "ColossalTree": ["Árvore Colossal de {P}", "Gigante de {M} e raízes", "Árvore-ancestral de {P}"],
    "FungusField": ["Campo de Cogumelos de {P}", "Anel de Fadas de {M}", "Floresta de Fungos de {P}"],
    "Bones": ["Ossada Colossal de {P}", "Restos de Leviatã em {P}", "Costelas de {M}"],
    "Reef": ["Recife de {M} de {P}", "Atol de {M}", "Jardim de {M} submerso"],
    "PetrifiedFall": ["Cachoeira Petrificada de {P}", "Cortina Mineral de {M}", "Queda de {M} congelada"],
    "VentField": ["Campo de Gêiseres de {P}", "Fumarolas de {M}", "Respiros de {M}"],
    "SpecialLake": ["Lago Especial de {M}", "Bacia de {M} de {P}", "Espelho de {M}"],
    "Penitentes": ["Penitentes de Gelo de {P}", "Torres de Gelo de {M}", "Lâminas de {M}"],
    "LavaTube": ["Tubo de Lava de {P}", "Caverna de Fogo em {P}", "Túnel de {M}"],
    "Meteorite": ["Meteorito de {M} em {P}", "Bloco Estranho de {M}", "Núcleo Metálico de {M}"],
}
# fix template typo (keep pure ascii-safe names)
NAME_TEMPLATES["PillarField"] = ["Floresta de Pilares de {M}", "Pináculos de {M} em {P}", "Campo de Agulhas de {M}"]

TEXT_TEMPLATES = {
    "Arch": "Um vão de {m} sustentado apenas pela erosão, mais alto que qualquer ponte da Diáspora.",
    "Spire": "Uma torre de {m} trabalhada pelo vento ao longo de milênios, visível de muito longe.",
    "Crater": "Uma bacia circular de {m} onde o céu se reflete na água parada.",
    "Dome": "Uma elevação lisa de {m} rompendo a planície como uma bolha de pedra.",
    "DomeCrater": "Um cone de {m} com a cratera aberta para o céu, ainda respirando calor.",
    "Columns": "Colunas de {m} lado a lado, como um órgão de pedra afinado pelo vento.",
    "Geode": "Uma câmara oca de {m} que guarda cristais maiores que pessoas.",
    "PillarField": "Milhares de pilares de {m} emergindo do solo em todas as direções.",
    "Mesa": "Um planalto isolado de {m} com paredes verticais e topo plano.",
    "Rings": "Anéis concêntricos de {m} desenhados como ondas congeladas na paisagem.",
    "Terraces": "Degraus naturais de {m} cheios de piscinas que espelham o céu.",
    "Fissure": "Uma fenda profunda em {m} onde a luz não chega ao fundo.",
    "CrystalBeams": "Vigas de {m} cravadas no solo como espadas de cristal gigante.",
    "Spheres": "Esferas perfeitas de {m} espalhadas como ovos petrificados.",
    "Dune": "Uma montanha de areia de {m} esculpida pelo vento em cristas vivas.",
    "ColossalTree": "Uma árvore colossal de proporções pré-glaciais erguendo a copa sobre o mundo.",
    "FungusField": "Cogumelos gigantes de {m} formando uma floresta em miniatura.",
    "Bones": "Uma ossada colossal de {m} semi-enterrada, maior que qualquer animal vivo.",
    "Reef": "Um recife de {m} onde a vida construiu arquitetura com o próprio corpo.",
    "PetrifiedFall": "Uma cachoeira de {m} congelada no meio da queda, pedra virada rio.",
    "VentField": "Respiros de vapor subindo de {m} com crostas coloridas ao redor.",
    "SpecialLake": "Um lago de {m} com superfície de espelho e margens impossíveis.",
    "Penitentes": "Lâminas de gelo inclinadas na direção do sol, esculpidas pelo vapor.",
    "LavaTube": "Um túnel de {m} vitrificado por dentro, com pingentes congelados no teto.",
    "Meteorite": "Um bloco estranho de {m} meio enterrado, com bacia de vidro de impacto.",
}

# Variant lines per shape; the entry's own list number picks one, so the
# main random stream (and with it every shape, size and material) is untouched.
TEXT_MORE = {
    "Arch": ["O arco de {m} enquadra o horizonte como uma porta sem parede.", "Duas pernas de {m} e nada no meio: o vento levou o resto."],
    "Spire": ["Uma agulha de {m} tão fina que parece impossível de pé.", "O pilar de {m} marca o caminho há mais tempo que qualquer mapa."],
    "Crater": ["Um impacto antigo deixou esta tigela de {m}, de borda alta e fundo calmo.", "A borda de {m} guarda o eco de um céu que caiu."],
    "Dome": ["Um dorso de {m} arredondado pela erosão, liso como casca de ovo.", "A cúpula de {m} se ergue sozinha, sem montanha que a explique."],
    "DomeCrater": ["Um vulcão-escudo de {m} com a boca aberta e quente.", "A cratera no topo do domo de {m} ainda solta fumaça fina."],
    "Columns": ["Prismas de {m} encaixados como favos, partidos pelo frio.", "Uma calçada de colunas de {m} desce até onde a vista alcança."],
    "Geode": ["Uma bolha de {m} partida ao meio, forrada de cristais por dentro.", "Por fora, rocha comum; por dentro, uma catedral de {m}."],
    "PillarField": ["Um labirinto de torres de {m} onde é fácil perder o rumo.", "Pináculos de {m} se apertam uns contra os outros como uma multidão."],
    "Mesa": ["Uma ilha de {m} no céu, com paredes que nenhum rio conseguiu vencer.", "As camadas de {m} contam a idade do mundo, uma faixa por era."],
    "Rings": ["Círculos de {m} desenhados no chão com precisão de compasso.", "Visto do alto, o anel de {m} parece um olho aberto para o céu."],
    "Terraces": ["Piscinas em degrau de {m} transbordam umas nas outras.", "Bacias de {m} escalonadas como um anfiteatro natural."],
    "Fissure": ["Uma rachadura de {m} tão estreita que dois passos a atravessam.", "As paredes de {m} da fenda quase se tocam lá no fundo."],
    "CrystalBeams": ["Um feixe de cristais de {m} brota do chão como um leque.", "Vigas de {m} refletem a luz em cores que a pedra não tem."],
    "Spheres": ["Bolas de {m} rolaram até aqui e nunca mais se moveram.", "Concreções de {m} quase perfeitas, alinhadas como contas."],
    "Dune": ["Uma duna de {m} que canta quando o vento muda.", "A crista de {m} se move um palmo por ano, sempre na mesma direção."],
    "ColossalTree": ["O tronco é tão largo que leva minutos para contornar a pé.", "Uma linhagem-semente que nunca parou de crescer."],
    "FungusField": ["Chapéus de {m} do tamanho de casas, abrigando o chão do sol.", "Um bosque de {m} que brilha fraco depois do anoitecer."],
    "Bones": ["Costelas de {m} se erguem do chão como os arcos de um salão.", "O crânio de {m} ainda olha na direção do mar que secou."],
    "Reef": ["Colônias de {m} empilhadas camada sobre camada por milênios.", "Um atol de {m} construído grão a grão por vidas minúsculas."],
    "PetrifiedFall": ["Uma cortina de {m} que parou no ar e virou pedra.", "Os lóbulos de {m} descem a parede como cera derretida."],
    "VentField": ["Cones de {m} soltam vapor no ritmo de uma respiração lenta.", "O chão de {m} chia e estala sob os pés."],
    "SpecialLake": ["Uma bacia de {m} onde nada flutua do jeito esperado.", "As margens de {m} cristalizaram em placas que estalam ao sol."],
    "Penitentes": ["Uma floresta de lâminas de gelo, todas inclinadas para o mesmo lado.", "Pontas de gelo da altura de pessoas, como uma procissão parada."],
    "LavaTube": ["Um rio de lava esvaziado deixou este túnel de {m}.", "Claraboias no teto do tubo de {m} deixam entrar fachos de luz."],
    "Meteorite": ["Um fragmento de {m} vindo de outro sistema, ainda magnetizado.", "A pedra-do-céu de {m} afundou no chão e vitrificou tudo ao redor."],
}

PLACES = ["da Planície Vermelha", "do Vale Fundo", "da Costa Esquecida", "do Planalto Norte",
          "da Bacia Seca", "do Mar Interior", "da Cordilheira Longínqua", "do Deserto Branco",
          "da Clareira Antiga", "do Canyon Central", "da Serra Azul", "do Lago Salgado",
          "da Floresta Alta", "do Campo de Cinzas", "da Margem Sul", "do Vale dos Ventos"]
ADJS = ["Solitário", "Silencioso", "Ancestral", "Perdido", "Colossal", "Escondido", "Vasto", "Antigo"]

LIFE_SHAPES = {"ColossalTree", "FungusField", "Reef", "Arch", "Terraces"}


def existing_ids():
    # Ids das fases 1-4: entradas do RON sem v10_only:true (idempotente).
    ids = set()
    for line in io.open(RON, encoding="utf-8").read().splitlines():
        m = re.search(r"\(id:\s*(\d+)", line)
        if m and "v10_only: true" not in line:
            ids.add(int(m.group(1)))
    return ids


def family_biomes():
    """Mapa classe -> ids de bioma, extraido de src/universe/biome.rs."""
    src = io.open(os.path.join(ROOT, "src", "universe", "biome.rs"), encoding="utf-8").read()
    pairs = re.findall(r"(?:def|fr)\(\s*(\d+),\s*\"[^\"]+\",\s*(?:BiomeClass::)?([A-Za-z]+)", src)
    alias = {"E": "ExoticBiosphere", "C": "CryoVolatileWorld", "T": "TidalLockedWorld",
             "A": "HyperAridWorld", "D": "DenseAtmosphereWorld", "R": "RadiationWorld",
             "M": "MetallicWorld", "O": "OceanIceWorld", "V": "VolcanicWorld", "H": "HydrocarbonWorld"}
    out = {}
    for i, c in pairs:
        out.setdefault(alias.get(c, c), []).append(int(i))
    return out


FAMILY_BIOMES = family_biomes()
SUBB_BY_SHAPE = {
    "ColossalTree": ["DenseForest", "Woodland", "FernGrove"],
    "FungusField": ["DenseForest", "FernGrove", "BioluminescentPrairie"],
    "Reef": ["CoastalGrove", "Mangrove", "Riparian"],
    "Terraces": ["Riparian", "Meadow", "CoastalGrove"],
    "Arch": ["Rocky", "Barren"],
    "Spire": ["Rocky", "Barren", "Upland"],
    "Mesa": ["Rocky", "DryMeadow"],
    "Dome": ["Rocky", "Barren", "SaltFlat"],
    "DomeCrater": ["ScoriaFields", "AshDunes"],
    "Columns": ["Rocky", "SaltFlat", "SnowCrystals"],
    "Geode": ["Rocky", "Barren"],
    "PillarField": ["Rocky", "DryMeadow"],
    "Rings": ["SaltFlat", "DryMeadow", "Barren"],
    "Fissure": ["Rocky", "ScoriaFields"],
    "CrystalBeams": ["Rocky", "SnowCrystals", "ScoriaFields"],
    "Spheres": ["SaltFlat", "Rocky", "AshDunes"],
    "Dune": ["DuneSea", "SaltFlat"],
    "Bones": ["Barren"],
    "PetrifiedFall": ["Rocky", "Barren"],
    "VentField": ["SulfurCaldera", "ScoriaFields", "AshDunes"],
    "SpecialLake": ["Riparian", "Reedbed", "SaltFlat"],
    "Penitentes": ["IcePlateau", "Permafrost", "SnowCrystals"],
    "LavaTube": ["ScoriaFields", "SulfurCaldera"],
    "Meteorite": ["Barren", "Rocky"],
    "Crater": ["Barren", "Rocky", "SaltFlat", "IcePlateau"],
    "TitanTree": ["DenseForest", "FernGrove", "Woodland"],
    "AbyssWell": ["Rocky", "Barren"],
    "SkyIslands": ["Meadow", "Woodland", "Upland"],
    "LeviathanBones": ["Barren", "Rocky", "DuneSea"],
}

# Maravilhas titânicas: escalam de uma versao "vista por inteiro" (pequena,
# dentro do alcance carregado) ate uma versao que atravessa a geracao
# (4 km de arvore, poco ate o nucleo, ossada de 7 km).
TITANIC = [
    (701, "Árvore do Mundo", "TitanTree", 180, 130, 131, 0, 0, ["ExoticBiosphere"], ["Living"], 1.8,
     "Quatro quilômetros de tronco: a maior árvore viva, escalável por dentro da geração."),
    (702, "Árvore de Âmbar Colossal", "TitanTree", 150, 130, 808, 0, 0, ["ExoticBiosphere"], ["Living"], 1.6,
     "Seiva dourada solidificada em camadas ao longo de quilômetros de casca."),
    (703, "Árvore Titan de Cristal", "TitanTree", 60, 130, 294, 0, 0, ["RadiationWorld"], [], 1.5,
     "Um tronco mineral que cresce em prismas de quartzo em vez de galhos."),
    (704, "Poço do Abismo", "AbyssWell", 180, 278, 296, 0, 273, ["Any"], [], 2.0,
     "Um poço que desce até o núcleo do planeta, com escada espiral, galerias e um lago de lava no fundo."),
    (705, "Poço da Vigília", "AbyssWell", 20, 284, 802, 0, 270, ["Any"], [], 1.4,
     "Um poço de trezentos metros com uma câmara iluminada no fundo, feito para descer inteiro."),
    (706, "Arquipélago Suspenso", "SkyIslands", 170, 282, 131, 0, 270, ["ExoticBiosphere"], ["Living"], 1.6,
     "Ilhas flutuantes com cachoeiras eternas, presas ao céu por raízes e pontes de pedra."),
    (707, "Ilhas da Manhã", "SkyIslands", 60, 279, 133, 0, 0, ["ExoticBiosphere"], ["Living"], 1.2,
     "Pequenas ilhas de musgo pairando baixo o bastante para se ver o conjunto do chão."),
    (708, "Leviatã Primordial", "LeviathanBones", 180, 804, 803, 0, 0, ["Any"], ["Flesh"], 2.0,
     "Sete quilômetros de vértebras, costelas e um crânio que sozinho é maior que uma vila."),
    (709, "Fóssil do Grande Nadador", "LeviathanBones", 60, 804, 823, 0, 0, ["OceanIceWorld"], [], 1.4,
     "Restos de um nadador antigo incrustados de conchas e sulfato."),
    (710, "Cidadela do Poço Fundo", "AbyssWell", 90, 284, 802, 0, 275, ["HyperAridWorld"], [], 1.6,
     "Um poço profundo com galerias habitáveis e salmoura brilhante no fundo."),
]


def main():
    have = existing_ids()
    missing = [n for n in range(1, 701) if n not in have]
    rng = random.Random(0x5EED_F17E)
    used_names = set()
    entries = []
    shape_names = list(SHAPES.keys())
    for n in missing:
        flesh = 501 <= n <= 550
        lowg = 601 <= n <= 650 and rng.random() < 0.6
        skyish = 551 <= n <= 600
        limit = n >= 651
        if flesh:
            shape = rng.choice(["Bones", "Arch", "Spire", "Geode", "FungusField", "Dome", "Fissure"])
            fam = ANY
            req = ["Flesh"]
            main_pool = [803, 804, 826, 28]
            accent_pool = [804, 803, 802, 826]
            liquids = [0]
            size_lo, size_hi = 35, 100
        elif skyish:
            shape = rng.choice(["Arch", "Rings", "Dome", "Spire", "Dune"])
            fam = rng.choice([ARID, ROCKY, COLD, LIFE, ANY])
            req = []
            main_pool = [282, 278, 1, 286, 290, 293]
            accent_pool = [288, 292, 279, 825, 294]
            liquids = [0]
            size_lo, size_hi = 50, 150
        elif lowg or limit:
            shape = rng.choice(shape_names)
            fam = ANY
            req = ["LowG"] if lowg else []
            _, main_pool, accent_pool, (size_lo, size_hi), liquids = SHAPES[shape]
        else:
            # Salts the shape choice by the list number so neighbours differ.
            shape = shape_names[(n * 7 + rng.randrange(len(shape_names))) % len(shape_names)]
            fam = rng.choice(SHAPES[shape][0])
            _, main_pool2, accent_pool2, (size_lo, size_hi), liquids = SHAPES[shape]
            main_pool, accent_pool = main_pool2, accent_pool2
            if limit:
                req = []
            else:
                req = []
        if not flesh and not lowg and not skyish:
            pass
        # coherent material pools per shape when not flesh
        if not flesh:
            _, main_pool, accent_pool, (size_lo, size_hi), liquids = SHAPES[shape]
            fam = fam if skyish or lowg or limit else rng.choice(SHAPES[shape][0])
        main = rng.choice(main_pool)
        accent = rng.choice([a for a in accent_pool if a != main] or accent_pool)
        liquid = rng.choice(liquids) if liquids else 0
        if liquid and "Air" not in req:
            req = req + ["Air"]
        if shape in LIFE_SHAPES and rng.random() < 0.5 and "Living" not in req and not flesh:
            fam = LIFE if fam == ANY else fam
            req = req + ["Living"]
        if shape == "ColossalTree" and "Living" not in req:
            req = req + ["Living"]
        size = rng.uniform(size_lo, size_hi)
        rarity = round(rng.uniform(0.4, 1.4) if not limit else rng.uniform(0.3, 0.8), 2)
        tmpl = rng.choice(NAME_TEMPLATES[shape])
        mat = MAT_NAME.get(main, "pedra")
        name = (tmpl.replace("{M_cap}", mat.capitalize()).replace("{M}", mat)
                .replace("{P}", rng.choice(PLACES)).replace("{A}", rng.choice(ADJS)))
        for bad, good in [("em da ", "na "), ("em do ", "no "), ("de da ", "da "), ("de do ", "do "),
                          ("sobre da ", "sobre a "), ("sobre do ", "sobre o ")]:
            name = name.replace(bad, good)
        # Repeated names take a place of their own (not a bare "Maior" or
        # "Antigo"); a private stream keeps the main draw unchanged.
        local = random.Random(n * 7919)
        base = name
        own = next((p for p in PLACES if base.endswith(p[3:])), None)
        for attempt in range(60):
            if name not in used_names:
                break
            # Same gender as the place it replaces ("da"/"do"), so the
            # preposition already in the name still agrees.
            place = local.choice([p for p in PLACES if not own or p[:3] == own[:3]])
            # Swap the place already in the name instead of stacking two.
            name = base[: -len(own) + 3] + place[3:] if own else f"{base} {place}"
        else:
            name = f"{base} nº {n}"
        used_names.add(name)
        variants = [TEXT_TEMPLATES[shape]] + TEXT_MORE[shape]
        text = variants[n % len(variants)].replace("{m}", mat)
        if size >= 100:
            text += " Grande o bastante para desviar o vento ao redor."
        elif size >= 60:
            text += " Domina o horizonte por quilômetros."
        else:
            text += " De longe parece pouca coisa; de perto, revela detalhes sem fim."
        if flesh:
            text += " A superfície pulsa devagar, como se respirasse."
        elif "LowG" in req:
            text += " Só fica de pé porque a gravidade aqui é fraca."
        elif "Living" in req:
            text += " A vida local se agarra às suas sombras."
        elif liquid:
            text += " Um líquido raro se acumula nas partes baixas."
        # Bioma(s) e sub-bioma(s) proprios: a selecao no Rust exige o ponto
        # exato (biome_at + ecology::region) dentro destas listas.
        biomes = []
        if fam != ANY:
            pool = sorted({b for c in fam for b in FAMILY_BIOMES.get(c, [])})
            if pool:
                biomes = sorted(rng.sample(pool, min(len(pool), rng.choice([2, 3, 3, 4]))))
        sub_pool = SUBB_BY_SHAPE.get(shape, [])
        subbiomes = [rng.choice(sub_pool)] if sub_pool and rng.random() < 0.85 else []
        if flesh:
            biomes = []
            subbiomes = ["Barren"]
        entries.append((n, name, shape, round(size, 1), main, accent, 0, liquid, fam, req, rarity, text, biomes, subbiomes))
    # Titanic wonders (ids 701+): same builders, extreme scales.
    for e in TITANIC:
        n, name, shape, size, main, accent, lining, liquid, fam, req, rarity, text = e
        biomes = [] if "Flesh" in req else sorted({b for c in fam for b in FAMILY_BIOMES.get(c, [])})[:3]
        sub_pool = SUBB_BY_SHAPE.get(shape, [])
        subbiomes = [sub_pool[0]] if sub_pool else []
        entries.append((n, name, shape, float(size), main, accent, lining, liquid, fam, req, rarity, text, biomes, subbiomes))
    lines = [
        "# Gerado por tools/gen_phase5.py — nao editar a mao; rode o gerador.",
        f"# ids originais (fases 1-4): {len(have)}; faltantes + titanicas: {len(entries)}.",
        "W5 = [",
    ]
    for e in entries:
        lines.append("    " + repr(e) + ",")
    lines.append("]")
    lines.append(f"V10_ONLY_IDS = frozenset({sorted(e[0] for e in entries)!r})")
    io.open(OUT, "w", encoding="utf-8", newline="\n").write("\n".join(lines) + "\n")
    print("phase5:", len(entries), "entries ->", OUT)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
