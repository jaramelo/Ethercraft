"""Generates assets/wonders/maravilhas.ron (phase 1: six shapes).

Each row: (list number, name, shape, size m, main, accent, lining, liquid,
families, requires, rarity, text). Block ids are the game's own:
  1 basalto · 24 rocha vulcânica · 28 micélio · 133 musgo · 130 casca
  131 folhagem · 134 vidro · 184 obsidiana · 21 piche · 23 gelo criogênico
  278 granito · 279 gnaisse · 282 arenito · 284 calcário · 285 mármore
  286 halita · 287 gipsita · 288 riolito · 289 andesito · 290 anortosito
  291 peridotito · 292 enxofre · 293 tolina · 294 quartzo · 295 silício púrpura
  296 fluorita · 297 bismuto · 299 nódulo de manganês
  802 lâmpada bioluminescente · 803 carne · 804 osso · 808 âmbar
  821 sínter · 822 óxido de ferro · 823 sulfato · 824 gelo azul
  825 geada N2 · 826 depósito de pluma · 827 areia orgânica · 828 autunita · 829 ocre
Liquids: 270 água · 271 metano · 272 nitrogênio · 273 lava · 274 ácido
  275 salmoura · 276 enxofre fundido · 277 amônia.
Families: biome classes, or Any. Requires: Living, Flesh, LowG, Air, Cold, Hot.
"""
import os

ARID = ["HyperAridWorld", "TidalLockedWorld"]
ROCKY = ["HyperAridWorld", "TidalLockedWorld", "MetallicWorld", "RadiationWorld", "ExoticBiosphere", "OceanIceWorld"]
LIFE = ["ExoticBiosphere", "HyperAridWorld", "TidalLockedWorld", "OceanIceWorld"]
VOLC = ["VolcanicWorld"]
COLD = ["CryoVolatileWorld", "OceanIceWorld"]
ACID = ["DenseAtmosphereWorld"]
HC = ["HydrocarbonWorld"]
ANY = ["Any"]

W = [
    # —— A1 Arcos e pontes naturais ——
    (42, "Arco Continental", "Arch", 140, 282, 288, 0, 0, ARID, [], 1.0, "Ponte de arenito vermelho com vão de mais de cem metros sobre o desfiladeiro."),
    (254, "Arco de Granito Duplo", "Arch", 90, 278, 279, 0, 0, ROCKY, [], 0.8, "Granito esculpido pela erosão em um vão gigante e limpo."),
    (354, "Arco de Basalto Marinho", "Arch", 100, 1, 24, 0, 0, ["OceanIceWorld", "ExoticBiosphere", "VolcanicWorld"], [], 0.9, "Ponte de basalto negro que nasce direto do chão vulcânico."),
    (434, "Arco de Pedra-da-Lua", "Arch", 60, 290, 285, 0, 0, ROCKY, [], 0.6, "Feldspato branco que brilha azulado ao luar."),
    (263, "Ponte de Conglomerado Suspensa", "Arch", 70, 282, 289, 0, 0, ARID, [], 0.6, "Seixos gigantes cimentados formando um arco entre paredes."),
    (107, "Ponte de Micélio Calcificado", "Arch", 60, 821, 28, 0, 0, LIFE, ["Living"], 0.6, "Restos mineralizados de um fungo colunar ancestral cruzando o vale."),
    (644, "Ponte de Basalto de Baixa Gravidade", "Arch", 180, 1, 24, 0, 0, ANY, ["LowG"], 1.4, "Um vão que só se sustenta porque este mundo pesa pouco."),
    (363, "Ponte de Travertino Natural", "Arch", 70, 284, 821, 0, 0, LIFE, [], 0.6, "Calcário depositado por fontes minerais formando um túnel aberto."),
    (167, "Ponte de Lava Solidificada", "Arch", 60, 184, 1, 0, 0, VOLC, [], 1.0, "Faixa de rocha negra suspensa sobre onde o magma já correu."),
    (17, "Ponte de Tronco Caído", "Arch", 90, 130, 133, 0, 0, LIFE, ["Living"], 0.8, "Uma árvore ancestral tombada sobre o terreno, única travessia natural."),
    (313, "Ponte de Troncos Entrelaçados", "Arch", 60, 130, 131, 0, 0, LIFE, ["Living"], 0.6, "Raízes de duas árvores trançadas numa passarela viva."),
    (449, "Ponte de Quartzo Translúcido", "Arch", 50, 134, 294, 0, 0, ["RadiationWorld", "HyperAridWorld", "MetallicWorld"], [], 0.4, "Um arco fino de cristal que deixa a luz atravessar a pedra."),
    (509, "Bosque das Árvores-Costela", "Arch", 50, 804, 803, 0, 0, ANY, ["Flesh"], 1.0, "Troncos brancos curvados em pares, como a caixa torácica de algo soterrado."),
    (526, "Abismo das Mandíbulas", "Arch", 70, 804, 803, 0, 0, ANY, ["Flesh"], 0.8, "Arcos de dentes calcificados à volta de uma fenda."),
    (551, "Cânion de Rocha-Carne", "Arch", 80, 288, 803, 0, 0, ANY, ["Flesh"], 0.6, "Pedra vermelha com veios que imitam gordura e tendões."),
    (65, "Muro de Gnaisse Dobrado", "Arch", 90, 279, 278, 0, 0, ROCKY, [], 0.6, "Camadas de rocha dobradas pela tectônica numa onda gigante."),
    (552, "Garganta de Escória Afiada", "Arch", 50, 24, 184, 0, 0, VOLC, [], 0.6, "Lava aa endurecida num arco de pontas cortantes."),
    (630, "Crista de Iápeto", "Arch", 170, 290, 1, 0, 0, ["CryoVolatileWorld", "OceanIceWorld", "RadiationWorld"], [], 0.5, "Fragmento de uma muralha equatorial deixada pela queda de um anel."),
    # —— A2 Pilares e monólitos ——
    (55, "Chaminé de Fada", "Spire", 30, 282, 1, 0, 0, ARID, [], 1.2, "Pilar de rocha macia equilibrando uma pedra escura como chapéu."),
    (89, "Pedra Equilibrada", "Spire", 36, 289, 278, 0, 0, ROCKY, [], 1.0, "Um rochedo de muitas toneladas sobre uma base minúscula."),
    (360, "Monólito de Brecha Vulcânica", "Spire", 70, 24, 1, 0, 0, VOLC, [], 1.0, "Núcleo endurecido de um vulcão cuja encosta já foi levada."),
    (365, "Colunas de Arenito com Chapéu", "Spire", 34, 282, 24, 0, 0, ARID, [], 0.9, "Pilares brancos com blocos escuros pesados no topo."),
    (260, "Monólito Fendido ao Meio", "Spire", 80, 278, 279, 0, 0, ROCKY, [], 0.7, "Torre de granito cortada de alto a baixo por uma fenda reta."),
    (441, "Monólito de Obsidiana Dourada", "Spire", 60, 184, 292, 0, 0, VOLC, [], 0.6, "Vidro vulcânico negro com brilho dourado nas arestas."),
    (324, "Pilar de Líquen Negro", "Spire", 50, 1, 826, 0, 0, COLD + ["ExoticBiosphere"], [], 0.6, "Monólito coberto por um organismo escuro que guarda calor."),
    (32, "Pilar de Guano Cristalizado", "Spire", 40, 287, 286, 0, 0, ["OceanIceWorld", "ExoticBiosphere"], [], 0.6, "Torre branca formada por milênios de depósitos mineralizados."),
    (147, "Monólito Magnético", "Spire", 55, 822, 299, 0, 0, ["MetallicWorld"], [], 1.2, "Pilar rico em ferro inclinado pelo campo magnético antigo."),
    (22, "Monte-Cupinzeiro Catedral", "Spire", 80, 829, 822, 0, 0, LIFE, ["Living"], 1.0, "Torre de barro cimentado com chaminés de ventilação."),
    (102, "Torre de Cupins-Fungo", "Spire", 90, 829, 802, 0, 0, LIFE, ["Living"], 0.6, "Chaminé orgânica com um fungo luminoso cultivado no núcleo."),
    (304, "Torre de Musgo-Estalagmite", "Spire", 30, 821, 133, 0, 0, LIFE, ["Living"], 0.7, "Pilar fofo de musgo calcificado em volta de uma fonte morna."),
    (124, "Pilar de Fumo Fúngico", "Spire", 45, 28, 826, 0, 0, LIFE, ["Living"], 0.6, "Um fungo em chaminé que solta nuvens escuras de esporos."),
    (556, "Agulhas de Basalto Tortas", "Spire", 50, 1, 184, 0, 0, VOLC + ["TidalLockedWorld"], [], 0.8, "Torres negras inclinadas em ângulos ameaçadores."),
    (171, "Montanha de Enxofre Cristalino", "Spire", 55, 292, 823, 0, 0, VOLC + ACID, [], 0.9, "Cone coberto de agulhas amarelas que queimam azul à noite."),
    (601, "Árvore-Elevador", "Spire", 170, 130, 131, 0, 0, ANY, ["Living", "LowG"], 1.6, "Um tronco tão alto que só a baixa gravidade o deixa existir."),
    (574, "Labirinto de Colunas Derretidas", "Spire", 40, 184, 24, 0, 0, VOLC, [], 0.7, "Estruturas vulcânicas gotejantes como velas negras."),
    (320, "Árvore-Cascata de Seiva", "Spire", 40, 808, 130, 0, 0, LIFE, ["Living"], 0.5, "Resina dourada solidificada de uma árvore que já não existe."),
    (186, "Torre de Gelo Fumegante", "Spire", 45, 824, 825, 0, 0, COLD, [], 1.0, "Chaminé de gelo construída pelo vapor que congela ao sair."),
    (626, "Monte que Fura o Céu", "Spire", 175, 1, 825, 0, 0, ANY, ["LowG"], 0.8, "Um pico tão alto que o topo vive no quase-vácuo."),
    (153, "Pilar do Sopro do Mar", "Spire", 40, 1, 24, 0, 0, ["OceanIceWorld", "ExoticBiosphere"], [], 0.5, "Rochedo costeiro furado de onde jatos de água sobem."),
    (519, "Árvore-Dente", "Spire", 35, 804, 803, 0, 0, ANY, ["Flesh"], 0.9, "Galhos cinzentos que terminam em pontas de esmalte."),
    # —— A6 Crateras com lago ——
    (52, "Cratera com Ilha Central", "Crater", 130, 278, 1, 0, 270, LIFE, ["Air"], 1.2, "Lago perfeitamente redondo com um cone exato no meio."),
    (160, "Cratera de Impacto", "Crater", 160, 1, 24, 0, 0, ANY, [], 1.0, "Bacia circular deixada por um asteroide antigo."),
    (195, "Cratera de Gelo de Impacto", "Crater", 140, 23, 824, 0, 0, COLD, [], 1.2, "Uma bacia meteórica com um disco de gelo perene."),
    (480, "Oásis da Estrela Cadente", "Crater", 60, 134, 296, 0, 270, LIFE, ["Air"], 0.6, "Lagoa circular formada pelo impacto de um meteoro vítreo."),
    (61, "Poço Sem Fundo", "Crater", 40, 284, 133, 0, 270, LIFE, ["Air"], 1.0, "Abertura circular revelando um lago azul-profundo."),
    (78, "Pingo Explodido", "Crater", 50, 824, 23, 0, 270, COLD, ["Air"], 0.6, "Colina de núcleo de gelo que rompeu e virou lago."),
    (293, "Cratera de Gelo Seco Borbulhante", "Crater", 60, 825, 824, 0, 0, COLD, [], 0.8, "Poço polar onde o gelo sublima em jatos frios."),
    (424, "Cratera do Jardim Suspenso", "Crater", 120, 278, 133, 0, 270, LIFE, ["Living", "Air"], 0.8, "Caldeira antiga de paredes cobertas de verde até o lago."),
    (553, "Lago de Ácido Fervente", "Crater", 80, 823, 292, 0, 274, ACID, ["Air"], 1.2, "Cratera fumegante de líquido amarelo-esverdeado."),
    (67, "Lago de Lava Permanente", "Crater", 90, 1, 184, 0, 273, VOLC, [], 1.4, "Caldeira aberta com crostas negras sobre magma brilhante."),
    (75, "Lago Ácido Turquesa", "Crater", 70, 292, 823, 0, 274, VOLC + ACID, ["Air"], 0.8, "Água ácida rodeada de cristais amarelos de enxofre."),
    (79, "Lago de Asfalto Borbulhante", "Crater", 70, 827, 21, 0, 271, HC, ["Air"], 1.0, "Bacia escura e viscosa com ilhas sólidas."),
    (645, "Lago de Enxofre Líquido", "Crater", 70, 292, 822, 0, 276, VOLC, ["Air"], 0.9, "Enxofre fundido que muda de cor com a temperatura."),
    (667, "Lago de Amônia Azul", "Crater", 110, 824, 825, 0, 277, COLD, ["Air"], 1.0, "Oceano criogênico cercado por gelo duro como granito."),
    (666, "Praia de Metano", "Crater", 130, 827, 293, 0, 271, HC, ["Air"], 1.2, "Mar escuro de hidrocarbonetos sob a névoa laranja."),
    (523, "Cratera do Bolor Negro", "Crater", 60, 826, 803, 0, 0, ANY, ["Flesh"], 0.8, "Depressão devorada por uma crosta aveludada preta."),
    (318, "Cratera de Esporos Fosforescentes", "Crater", 70, 24, 828, 0, 0, LIFE, ["Living"], 0.6, "Vulcão apagado com névoa dourada de esporos."),
    (393, "Cratera de Gelo e Lava", "Crater", 60, 824, 1, 0, 273, COLD + VOLC, [], 0.5, "Abertura vulcânica dentro do gelo, cercada de vapor."),
    (87, "Cratera do Meteorito Metálico", "Crater", 80, 822, 299, 0, 0, ANY, [], 0.9, "Um bloco de ferro e níquel do espaço no centro da cratera."),
    (592, "Lagoa de Salmoura Morta", "Crater", 70, 286, 287, 0, 275, ARID, ["Air"], 0.8, "Águas densas cercadas de crostas brancas de sal."),
    (530, "Poço de Piche e Ossos", "Crater", 50, 21, 804, 0, 271, ANY, ["Flesh", "Air"], 0.6, "Lago negro de onde emergem crânios e vértebras."),
    (680, "Deserto de Albedo Espelhado", "Crater", 170, 825, 824, 0, 0, COLD, [], 0.6, "Gelo tão puro que reflete quase toda a luz."),
    # —— A7 Domos e montes ——
    (46, "Monólito Solitário", "Dome", 120, 278, 279, 0, 0, ROCKY, [], 1.4, "Montanha única e lisa de granito no meio da planície."),
    (157, "Domo de Granito Descascado", "Dome", 100, 278, 290, 0, 0, ROCKY, [], 1.0, "Cascas curvas de rocha soltando-se como uma cebola."),
    (256, "Domo de Sal e Enxofre", "Dome", 80, 286, 292, 0, 0, ARID + ACID, [], 1.0, "Colina branca e amarela em pleno deserto."),
    (356, "Domo de Sal Rosa", "Dome", 70, 286, 822, 0, 0, ARID, [], 0.9, "Sal colorido esculpido pela chuva em espirais."),
    (51, "Diapiro de Sal Azul", "Dome", 110, 286, 824, 0, 0, ARID + COLD, [], 0.7, "Montanha de sal cristalino que escorre como geleira."),
    (82, "Vulcão de Lama Fria", "DomeCrater", 50, 829, 26, 0, 0, ARID + LIFE, [], 0.9, "Cone perfeito que expele lama mineral morna."),
    (374, "Monte de Escória Vermelha", "DomeCrater", 70, 822, 24, 0, 0, VOLC + ARID, [], 1.2, "Cone de rocha porosa cor de ferrugem com cratera no topo."),
    (350, "Cones de Cinza", "DomeCrater", 80, 24, 1, 0, 0, VOLC, [], 1.0, "Vulcão simétrico com cratera espelhada."),
    (142, "Sambaqui", "Dome", 45, 284, 287, 0, 0, LIFE, ["Living"], 0.7, "Uma colina feita de trilhões de conchas ao longo de milênios."),
    (338, "Monte de Conchas Espirais", "Dome", 40, 284, 285, 0, 0, ["OceanIceWorld", "ExoticBiosphere"], [], 0.6, "Conchas cônicas gigantes empilhadas pelas correntes."),
    (550, "Monte de Cinzas e Ossos", "Dome", 50, 826, 804, 0, 0, VOLC, ["Flesh"], 0.6, "Colina cinzenta de restos calcinados."),
    (31, "Ilha-Casco Adormecida", "Dome", 70, 289, 133, 0, 0, LIFE, ["Living"], 0.6, "Um rochedo coberto de verde que parece a carapaça de um gigante."),
    (527, "Colmeia de Carne", "Dome", 50, 803, 804, 0, 0, ANY, ["Flesh"], 1.0, "Um monte de tecido com alvéolos que vibram."),
    (172, "Oásis de Água Artesiana", "DomeCrater", 50, 282, 133, 0, 270, ARID, ["Air"], 0.6, "Um monte no deserto com uma nascente cristalina no topo."),
    (268, "Planalto de Brecha de Impacto", "Dome", 90, 289, 1, 0, 0, ANY, [], 0.6, "Blocos de dezenas de rochas fundidos pelo calor de um impacto."),
    (96, "Cúpula de Gelo Seco Sublimante", "Dome", 90, 825, 826, 0, 0, COLD, [], 0.8, "Calota polar furada por poços que soltam gás frio."),
    (648, "Duna de Tolinas", "Dome", 100, 293, 827, 0, 0, HC, [], 1.2, "Montanha de areia orgânica vermelha e pegajosa."),
    (266, "Monte de Gipsita Branca", "Dome", 90, 287, 286, 0, 0, ARID, [], 0.9, "Areia de sulfato de cálcio, fria ao toque mesmo sob sol forte."),
    # —— A8 Campos de colunas ——
    (41, "Calçada de Basalto Hexagonal", "Columns", 70, 1, 24, 0, 0, VOLC + ROCKY, [], 1.4, "Escadarias de colunas geométricas perfeitas."),
    (430, "Pilares de Basalto Perolado", "Columns", 55, 1, 290, 0, 0, VOLC + ["OceanIceWorld"], [], 0.7, "Colunas cobertas por uma pátina iridescente."),
    (443, "Escadaria de Basalto e Musgo", "Columns", 60, 1, 133, 0, 0, LIFE, ["Living"], 1.0, "Degraus hexagonais cobertos de musgo esmeralda."),
    (697, "Planalto de Rocha Cantante", "Columns", 70, 1, 184, 0, 0, VOLC + ARID, [], 0.6, "Colunas ocas que tocam acordes conforme o vento."),
    (13, "Espiral de Bambu-Pedra", "Columns", 45, 130, 131, 0, 0, LIFE, ["Living"], 0.6, "Caules ocos que soam graves quando o vento passa."),
    (214, "Muralha de Bambu-Ferro", "Columns", 40, 822, 130, 0, 0, LIFE, ["Living"], 0.5, "Caules escuros duros como aço."),
    (646, "Chaminés de Sílica Ocas", "Columns", 50, 821, 294, 0, 0, LIFE + VOLC, [], 0.7, "Torres brancas de opala erguidas por fontes termais."),
    (7, "Torres de Estromatólitos", "Columns", 45, 284, 133, 0, 0, LIFE, ["Living"], 0.8, "Pilares calcários vivos de lagos rasos."),
    (152, "Floresta de Pináculos", "Columns", 70, 829, 282, 0, 0, ARID, [], 1.0, "Milhares de cones de pedra amarela erguendo-se da areia."),
    (288, "Campo de Torres de Sal", "Columns", 50, 286, 287, 0, 0, ARID, [], 0.8, "Pilares retorcidos de sal à beira de um mar seco."),
    (282, "Catarata em Escada de Basalto", "Columns", 60, 1, 824, 0, 0, COLD + VOLC, [], 0.5, "Degraus hexagonais de rocha e gelo."),
    (72, "Penitentes de Gelo Gigantes", "Columns", 60, 824, 825, 0, 0, COLD, [], 1.4, "Lâminas de gelo inclinadas na direção do sol."),
    (502, "Floresta de Cipós-Tendão", "Columns", 45, 803, 804, 0, 0, ANY, ["Flesh"], 0.8, "Fibras pálidas e tensas como ligamentos esticados."),
    (633, "Vale da Lava Fria", "Columns", 50, 285, 184, 0, 0, VOLC, [], 0.5, "Rocha branca fértil de uma lava que corre como água."),
    (372, "Lago Seco de Argila Hexagonal", "Columns", 70, 829, 26, 0, 0, ARID, [], 0.6, "Ladrilhos de seis lados com bordas viradas para cima."),
    (199, "Planície de Polígonos de Gelo", "Columns", 80, 23, 825, 0, 0, COLD, [], 1.0, "Rede infinita de hexágonos de contração térmica."),
    # —— A11 Geodos e câmaras ——
    (43, "Caverna dos Cristais Gigantes", "Geode", 40, 287, 294, 0, 0, ARID + VOLC, [], 1.0, "Câmara atravessada por vigas translúcidas de selenita."),
    (148, "Caverna de Ágata Oca", "Geode", 34, 288, 295, 0, 0, ROCKY + VOLC, [], 0.9, "Uma bolha de lava forrada de cristais roxos."),
    (426, "Catedral de Ametista", "Geode", 50, 288, 295, 0, 0, ROCKY, [], 0.7, "Geodo colossal de cristais roxos profundos."),
    (94, "Caverna de Fluorita Fluorescente", "Geode", 34, 284, 296, 0, 0, ROCKY + ["RadiationWorld"], [], 0.9, "Pedra comum de dia, neon roxo e verde à noite."),
    (15, "Caverna de Micélio Luminoso", "Geode", 30, 28, 802, 0, 0, LIFE, ["Living"], 1.0, "Fios fúngicos pendem do teto como fibra óptica azul."),
    (70, "Caverna de Gelo Azul Vitrificado", "Geode", 40, 824, 825, 0, 0, COLD, [], 1.2, "Gelo tão comprimido que é transparente como safira."),
    (359, "Caverna de Calcita Laranja", "Geode", 30, 284, 829, 0, 0, ROCKY, [], 0.6, "Cristais cor de âmbar que multiplicam a luz."),
    (642, "Caverna de Selenita Titânica", "Geode", 60, 287, 294, 0, 0, ARID, [], 0.6, "Vigas de cristal de cem metros formadas em águas termais."),
    (447, "Caverna de Bismuto Natural", "Geode", 30, 822, 297, 0, 0, ["MetallicWorld", "VolcanicWorld"], [], 0.8, "Paredes metálicas em degraus iridescentes."),
    (139, "Gruta das Larvas Luminosas", "Geode", 34, 284, 802, 0, 0, LIFE, ["Living"], 0.8, "Teto coberto de fios brilhando azul como uma galáxia."),
    (343, "Caverna de Teias Fosforescentes", "Geode", 30, 284, 296, 0, 0, LIFE, ["Living"], 0.5, "Redes sedosas brilhando verde-limão no subsolo."),
    (421, "Gruta dos Cristais de Micélio", "Geode", 30, 285, 28, 0, 0, LIFE, ["Living"], 0.5, "Estalactites de quartzo cobertas de fungo branco."),
    (538, "Caverna dos Ovos Translúcidos", "Geode", 30, 803, 804, 0, 0, ANY, ["Flesh"], 0.8, "Câmara úmida forrada de esferas gelatinosas."),
    (10, "Coração de Âmbar", "Geode", 26, 130, 808, 0, 0, LIFE, ["Living"], 0.6, "Tronco oco gigante que guarda resina dourada."),
    (431, "Gruta de Estalactites de Jade", "Geode", 32, 291, 133, 0, 0, LIFE, [], 0.5, "Rocha verde translúcida com luz filtrada."),
    (259, "Caverna de Cristais de Celestina", "Geode", 34, 287, 824, 0, 0, ARID + COLD, [], 0.5, "Geodo revestido de cristais azul-celeste."),
    (684, "Caverna do Reator de Oklo", "Geode", 34, 284, 828, 0, 0, ["RadiationWorld"], [], 1.2, "Urânio natural que aquece a rocha em ciclos."),
    (623, "Caverna de Cherenkov", "Geode", 36, 1, 828, 0, 0, ["RadiationWorld", "OceanIceWorld"], [], 0.6, "Brilho azul nuclear em uma gruta escura."),
    (652, "Câmara de Falha Espelhada", "Geode", 34, 279, 297, 0, 0, ROCKY, [], 0.4, "Paredes polidas até virarem espelho pelo atrito tectônico."),
]


import sys
sys.path.insert(0, os.path.dirname(__file__))
from wonders_phase2 import W2  # noqa: E402
from wonders_phase3 import W3  # noqa: E402
from wonders_phase4 import W4, RESHAPE  # noqa: E402
from wonders_phase5 import W5, V10_ONLY_IDS  # noqa: E402
W += W2 + W3 + W4 + W5
W = [(e[0], e[1], RESHAPE.get(e[0], e[2])) + tuple(e[3:]) for e in W]


def ron_list(xs):
    return "[" + ", ".join(f'"{x}"' for x in xs) + "]"


lines = ["// Generated by tools/gen_wonders.py — edit there, then rerun.", "["]
seen = set()
for e in W:
    (n, name, shape, size, main, accent, lining, liquid, fam, req, rarity, text) = e[:12]
    biomes, subbiomes = (e[12], e[13]) if len(e) > 12 else ([], [])
    assert n not in seen, n
    seen.add(n)
    biomes_str = "[" + ", ".join(str(b) for b in biomes) + "]"
    lines.append(
        f'    (id: {n}, name: "{name}", shape: {shape}, size: {float(size)}, main: {main}, accent: {accent}, '
        f'lining: {lining}, liquid: {liquid}, families: {ron_list(fam)}, requires: {ron_list(req)}, v10_only: {str(n in V10_ONLY_IDS).lower()}, '
        f'biomes: {biomes_str}, subbiomes: {ron_list(subbiomes)}, '
        f'rarity: {float(rarity)}, text: "{text}"),'
    )
lines.append("]")
out = os.path.join(os.path.dirname(__file__), "..", "assets", "wonders", "maravilhas.ron")
os.makedirs(os.path.dirname(out), exist_ok=True)
open(out, "w", encoding="utf-8", newline="\n").write("\n".join(lines) + "\n")
print(len(W), "wonders")
