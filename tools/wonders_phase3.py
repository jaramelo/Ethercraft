"""Phase 3 wonders (life and remains). Imported by gen_wonders.py.

Shapes: ColossalTree (main trunk, accent crown), FungusField (main stalk,
accent cap), Bones (main bone, accent pool under it), Reef (main column or
shell, accent bands), PetrifiedFall (main cliff, accent curtain).

Blocks: 130 tronco · 131 folhagem · 28 micélio · 802 biolâmpada · 804 osso
808 âmbar · 803 tecido quimera · 262 lodo de hidrocarbonetos · 284 calcário
285 mármore · 286 halita · 287 gipsita · 294 quartzo · 298 vidro de impacto
817/818/819 tapetes microbianos · 821 sínter · 822 óxido de ferro
824 gelo azul · 830+ minerais das maravilhas.
"""

ARID = ["HyperAridWorld", "TidalLockedWorld"]
LIFE = ["ExoticBiosphere", "HyperAridWorld", "TidalLockedWorld", "OceanIceWorld"]
VOLC = ["VolcanicWorld"]
COLD = ["CryoVolatileWorld", "OceanIceWorld"]
HYDRO = ["HydrocarbonWorld"]
ANY = ["Any"]

W3 = [
    # A13 Árvores colossais
    (1, "A Árvore-Mãe Colossal", "ColossalTree", 170, 130, 131, 0, 0, LIFE, ["Living"], 0.7, "Uma única árvore tão grande que suas raízes viram pontes e seus galhos abrigam florestas inteiras."),
    (222, "A Árvore-Poço", "ColossalTree", 110, 130, 131, 0, 0, LIFE, ["Living"], 0.8, "Uma árvore ancestral que bombeia água do lençol profundo e transborda pela copa."),
    (201, "O Bosque de Árvores-Gaiola", "ColossalTree", 100, 130, 133, 0, 0, LIFE, ["Living"], 0.8, "Estranguladoras cujo hospedeiro apodreceu, deixando torres ocas de raízes."),
    (210, "O Bosque de Árvores-Chaminé", "ColossalTree", 90, 130, 131, 0, 0, LIFE + COLD, ["Living"], 0.7, "Troncos ocos que canalizam o calor do solo e soltam plumas de vapor."),
    (301, "O Bosque de Árvores-Fuso", "ColossalTree", 70, 130, 131, 0, 0, ARID, ["Living"], 0.9, "Troncos inchados e ocos que guardam milhares de litros de água limpa."),
    (57, "O Vale dos Fulgeritos", "ColossalTree", 80, 298, 294, 0, 0, ARID + VOLC, [], 0.7, "Árvores de vidro fundido por milênios de raios, expostas pela erosão."),
    (234, "O Poço de Ossos de Âmbar", "Bones", 80, 804, 808, 0, 0, LIFE, ["Living"], 0.6, "Esqueletos inteiros selados em resina dourada numa antiga depressão."),
    # A14 Campos de fungos e plantas gigantes
    (4, "O Anel de Fadas Titânico", "FungusField", 110, 28, 802, 0, 0, LIFE, ["Living"], 0.8, "Um círculo perfeito de cogumelos bioluminescentes nascidos de um só micélio."),
    (213, "O Jardim de Cogumelos-Guarda-Chuva", "FungusField", 100, 28, 819, 0, 0, LIFE, ["Living"], 0.9, "Chapéus titânicos que criam zonas secas iluminadas por esporos."),
    (108, "O Bosque de Árvores-Balão", "FungusField", 90, 130, 831, 0, 0, LIFE, ["Living"], 0.6, "Copas infladas de hidrogênio que mantêm os troncos esticados para o alto."),
    (224, "O Bosque de Árvores-Casulo", "FungusField", 80, 130, 287, 0, 0, COLD + LIFE, ["Living"], 0.6, "Galhos envoltos em seda branca no inverno, como esculturas fantasmagóricas."),
    # A15 Ossadas colossais
    (21, "O Cemitério dos Leviatãs", "Bones", 150, 804, 804, 0, 0, ANY, [], 0.9, "Costelas monumentais e crânios de criaturas colossais de linhagens-semente extintas."),
    (34, "O Poço de Ossos Preservados", "Bones", 70, 804, 262, 0, 0, ANY, [], 0.7, "Um antigo poço de piche com esqueletos de predadores e presas expostos na borda."),
    (128, "O Anel de Ossos de Predadores", "Bones", 70, 804, 287, 0, 0, LIFE, ["Living"], 0.6, "Mandíbulas e presas gigantes arrastadas por gerações de criaturas territoriais."),
    (242, "O Ninho de Ossos e Vidro", "Bones", 70, 804, 298, 0, 0, VOLC, [], 0.7, "Costelas brancas sobre lascas de obsidiana numa cratera rasa."),
    (135, "A Represa de Ossos e Troncos", "Bones", 90, 804, 130, 0, 0, LIFE, ["Living"], 0.6, "Séculos de carcaças e madeira arrastadas pelas enchentes travando um rio."),
    # A16 Recifes, conchas e estromatólitos
    (125, "O Recife de Estromatólitos Terrestres", "Reef", 90, 842, 817, 0, 0, LIFE, ["Living"], 0.9, "Domos em camadas construídos por bactérias em fontes minerais quentes."),
    (245, "A Parede de Estromatólitos Cônicos", "Reef", 80, 284, 818, 0, 0, LIFE, ["Living"], 0.7, "Cones rochosos apontando para cima como uma cidade de pedra viva."),
    (25, "O Atol de Conchas Gigantes", "Reef", 120, 285, 837, 0, 0, LIFE, ["Living"], 0.6, "Um anel formado só por carapaças de moluscos titânicos."),
    (99, "O Santuário de Fósseis Espirais", "Reef", 90, 284, 838, 0, 0, ANY, [], 0.7, "Milhões de conchas gigantes petrificadas perfeitamente preservadas."),
    (133, "A Muralha de Conchas de Amonite", "Reef", 90, 283, 840, 0, 0, ANY, [], 0.7, "Espirais gigantes incrustadas lado a lado num paredão de folhelho."),
    (140, "O Atol de Esqueletos de Silício", "Reef", 100, 287, 821, 0, 0, ANY, [], 0.6, "Uma ilha branca e leve de carapaças de diatomáceas."),
    (229, "A Praia de Esqueletos de Ouriços", "Reef", 70, 285, 844, 0, 0, LIFE, ["Living"], 0.6, "Carapaças esféricas furadas que assobiam quando o vento passa."),
    (235, "A Barreira de Conchas de Bivalves Gigantes", "Reef", 80, 285, 840, 0, 0, LIFE, ["Living"], 0.6, "Valvas onduladas de dois metros encaixadas como escudos."),
    # A23 Cachoeiras petrificadas e cortinas minerais
    (68, "A Cachoeira de Sangue", "PetrifiedFall", 90, 824, 822, 0, 0, COLD, [], 0.8, "Uma geleira branca manchada por uma cascata vermelho-ferrugem de salmoura de ferro."),
    (184, "A Geleira de Sal", "PetrifiedFall", 110, 286, 287, 0, 0, ARID, [], 0.8, "Uma língua de sal cristalino descendo da montanha como um rio congelado."),
    (277, "A Cachoeira de Espuma Congelada", "PetrifiedFall", 80, 824, 23, 0, 0, COLD, [], 0.7, "Uma queda d'água que congelou no ar, deixando túneis ocos de gelo."),
    (341, "A Represa de Troncos e Ossos Petrificados", "PetrifiedFall", 90, 130, 804, 0, 0, LIFE + ARID, [], 0.6, "Uma muralha natural de madeira e costelas transformadas em pedra."),
    (544, "A Represa de Cadáveres Petrificados", "PetrifiedFall", 80, 803, 804, 0, 0, ANY, ["Flesh"], 0.8, "Gerações de criaturas arrastadas por enchentes tóxicas e cimentadas por minerais."),
]
