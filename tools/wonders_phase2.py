"""Phase 2 wonders (geology shapes). Imported by gen_wonders.py.

Wonder minerals: 830 opala · 831 selenita · 832 ametista · 833 jade
834 lápis · 835 malaquita · 836 crisocola · 837 quartzo rosa · 838 mica
839 pirita · 840 labradorita · 841 serpentinito · 842 travertino
843 turmalina negra · 844 calcita azul · 845 celestina · 846 jaspe
847 arenito ondulado
"""

ARID = ["HyperAridWorld", "TidalLockedWorld"]
ROCKY = ["HyperAridWorld", "TidalLockedWorld", "MetallicWorld", "RadiationWorld", "ExoticBiosphere", "OceanIceWorld"]
LIFE = ["ExoticBiosphere", "HyperAridWorld", "TidalLockedWorld", "OceanIceWorld"]
VOLC = ["VolcanicWorld"]
COLD = ["CryoVolatileWorld", "OceanIceWorld"]
ACID = ["DenseAtmosphereWorld"]
ANY = ["Any"]

W2 = [
    # A3 Florestas de pilares
    (47, "Torres de Calcário", "PillarField", 120, 284, 133, 0, 0, LIFE, [], 1.2, "Pilares verticais afiados cercados por neblina baixa."),
    (270, "Vale das Chaminés de Arenito Vermelho", "PillarField", 110, 846, 282, 0, 0, ARID, [], 1.0, "Milhares de torres delgadas e estriadas, uma floresta de pedra."),
    (92, "Floresta de Estalagmites de Sal", "PillarField", 90, 286, 287, 0, 0, ARID, [], 1.0, "Agulhas brancas afiadas esculpidas por chuvas raras."),
    (388, "Campo de Torres de Tufa", "PillarField", 90, 842, 821, 0, 0, LIFE + ARID, [], 0.8, "Pináculos rendados de carbonato erguidos de um lago alcalino."),
    (504, "Catedral de Fungos-Orelha", "PillarField", 80, 28, 803, 0, 0, ANY, ["Flesh"], 0.8, "Massas fúngicas cartilaginosas que lembram tecido vivo."),
    (511, "Floresta de Fungos-Zumbi", "PillarField", 80, 28, 829, 0, 0, LIFE, ["Living"], 0.6, "Chifres fúngicos laranja e negros brotando de carapaças."),
    (536, "Floresta de Tubos de Verme", "PillarField", 70, 804, 803, 0, 0, ANY, ["Flesh"], 0.8, "Chaminés pálidas de vermes cegos que se retraem à luz."),
    (590, "Floresta Petrificada em Cinza", "PillarField", 100, 826, 24, 0, 0, VOLC, [], 1.0, "Troncos cinzentos rígidos num deserto de poeira vulcânica."),
    (2, "Bosque de Troncos Petrificados", "PillarField", 90, 830, 130, 0, 0, LIFE + ARID, [], 0.9, "Uma floresta antiga transformada em opala e quartzo."),
    (23, "Recife de Coral Aéreo", "PillarField", 70, 284, 821, 0, 0, LIFE, ["Living"], 0.6, "Esqueletos calcários porosos no topo de penhascos."),
    (571, "Agulhas de Xisto Podre", "PillarField", 80, 283, 826, 0, 0, ROCKY + VOLC, [], 0.6, "Lascas cinzentas que desmoronam em pilares instáveis."),
    # A4 Mesas e estratos
    (165, "Mesa de Conglomerado", "Mesa", 140, 282, 289, 0, 0, ARID, [], 1.0, "Platô de seixos de todas as cores cimentados como mosaico."),
    (353, "Escadaria de Arenito Dourado", "Mesa", 130, 829, 282, 0, 0, ARID, [], 1.0, "Camadas de pedra amarela recuando em degraus perfeitos."),
    (349, "Falésia de Calcário Fendido", "Mesa", 120, 284, 133, 0, 0, LIFE, [], 0.8, "Platô branco cortado por fendas cheias de samambaias."),
    (445, "Cânion de Arenito Pastel", "Mesa", 130, 837, 847, 0, 0, ARID, [], 0.8, "Faixas de rosa, pêssego, lavanda e creme."),
    (346, "Cânion de Basalto Vermelho e Negro", "Mesa", 130, 1, 822, 0, 0, VOLC + ARID, [], 1.0, "Lava negra e solo oxidado em listras dramáticas."),
    (48, "Falésia de Minério Bandado", "Mesa", 140, 822, 299, 0, 0, ["MetallicWorld"], [], 1.4, "Paredão vermelho-sangue e prata com bilhões de anos de história."),
    (249, "Falésia de Calcário Oolítico", "Mesa", 110, 284, 285, 0, 0, LIFE + ["OceanIceWorld"], [], 0.7, "Bilhões de pequenas esferas minerais cimentadas."),
    (362, "Cânion de Riolito Listrado", "Mesa", 120, 288, 837, 0, 0, VOLC + ARID, [], 0.8, "Faixas fluidas rosa, creme e roxo congeladas na pedra."),
    (164, "Cânion de Estratificação Cruzada", "Mesa", 120, 282, 829, 0, 0, ARID, [], 0.8, "Antigas dunas de deserto petrificadas em diagonais."),
    (439, "Falésia de Giz Branco", "Mesa", 110, 285, 133, 0, 0, LIFE, ["Living"], 0.6, "Paredões imaculados coroados por flores silvestres."),
    (269, "Falésia de Serpentinito Verde", "Mesa", 100, 841, 285, 0, 0, ["OceanIceWorld", "ExoticBiosphere", "MetallicWorld"], [], 0.7, "Rocha lisa e cerosa verde-escura com veios brancos."),
    (369, "Falésia de Xisto Verde e Dourado", "Mesa", 100, 841, 839, 0, 0, ROCKY, [], 0.6, "Mica verde e pirita que cintilam ao sol."),
    (274, "Monte de Tufo Vulcânico", "Mesa", 100, 287, 829, 0, 0, VOLC, [], 0.8, "Rocha porosa esculpida em arcos e janelas."),
    (175, "Parede de Brecha Tectônica", "Mesa", 110, 289, 1, 0, 0, ROCKY, [], 0.6, "Fragmentos de rochas opostas esmagados e soldados."),
    (169, "Falésia de Ardósia Fina", "Mesa", 100, 283, 279, 0, 0, ROCKY, [], 0.6, "Placas planas gigantescas como folhas de um livro de pedra."),
    # A5 Anéis concêntricos e planícies pintadas
    (44, "Olho do Planeta", "Rings", 170, 282, 829, 0, 0, ARID, [], 1.4, "Anéis concêntricos perfeitos visíveis do alto como um alvo."),
    (109, "Cratera do Líquen Arco-Íris", "Rings", 90, 818, 819, 0, 0, LIFE, ["Living"], 0.8, "Anéis de dezenas de cores pintados por líquens milenares."),
    (368, "Planalto de Granito Orbicular", "Rings", 80, 278, 290, 0, 0, ROCKY, [], 0.6, "Círculos concêntricos na rocha que parecem olhos."),
    (436, "Planalto de Ágata Listrada", "Rings", 100, 829, 846, 0, 0, ARID + VOLC, [], 0.8, "Curvas concêntricas laranja, creme, vermelho e azul."),
    (63, "Espelho de Sal", "Rings", 170, 286, 287, 0, 0, ARID, [], 1.2, "Planície branca perfeitamente nivelada."),
    (432, "Espelho de Sal Rosa", "Rings", 150, 286, 837, 0, 0, ARID, [], 0.7, "Sal cristalino tingido de rosa-pastel."),
    (272, "Lago Seco de Bórax", "Rings", 120, 286, 821, 0, 0, ARID, [], 0.8, "Crostas brancas fofas como neve quente."),
    (174, "Vale das Pedras Deslizantes", "Rings", 140, 829, 26, 0, 0, ARID, [], 0.8, "Lago seco onde rochas deixam rastros na lama."),
    (155, "Lago de Mica Cintilante", "Rings", 90, 838, 287, 0, 0, ROCKY, [], 0.7, "Placas de mica que refletem o sol como espelhos."),
    (427, "Deserto de Opala Branca", "Rings", 110, 285, 830, 0, 0, ARID, [], 0.6, "Veios de opala que brilham com todas as cores a cada passo."),
    (90, "Deserto de Vidro Verde", "Rings", 140, 291, 134, 0, 0, ANY, [], 0.6, "Vidro natural formado pelo calor de um impacto antigo."),
    (568, "Deserto de Vidro Negro Estilhaçado", "Rings", 120, 184, 1, 0, 0, VOLC, [], 0.9, "Cacos de obsidiana que refletem o céu escuro."),
    (555, "Deserto de Cinzas Mortas", "Rings", 150, 826, 24, 0, 0, VOLC, [], 0.8, "Planície cinza-chumbo sem nenhuma cor."),
    (383, "Lago de Gelo Estrelado", "Rings", 100, 824, 825, 0, 0, COLD, [], 0.8, "Padrões radiais de gelo como estrelas gigantes."),
    # A9 Terraços com piscinas
    (53, "Terraços de Travertino", "Terraces", 110, 842, 821, 0, 270, LIFE + ARID, ["Air"], 1.2, "Piscinas em degraus brancos com água turquesa."),
    (377, "Cachoeira de Degraus de Calcita", "Terraces", 130, 842, 285, 0, 270, LIFE + ARID, ["Air"], 1.0, "Encosta inteira de terraços brancos transbordando água morna."),
    (428, "Terraços de Mármore e Água Azul", "Terraces", 110, 285, 842, 0, 270, LIFE, ["Air"], 0.8, "Degraus curvos de pedra branca polida com água safira."),
    (253, "Escadaria de Travertino Negro", "Terraces", 100, 299, 1, 0, 270, LIFE + VOLC, ["Air"], 0.6, "Piscinas escuras ricas em manganês."),
    (291, "Fonte Termal de Ferro Vermelho", "Terraces", 90, 822, 829, 0, 275, ARID + ["MetallicWorld"], ["Air"], 1.0, "Terraços ocre vibrante ao redor de água quente."),
    (119, "Barreira de Algas Calcárias", "Terraces", 90, 842, 133, 0, 270, LIFE, ["Living", "Air"], 0.7, "Represa branca e rendada construída por algas."),
    (458, "Catarata de Degraus de Musgo", "Terraces", 90, 133, 284, 0, 270, LIFE, ["Living", "Air"], 0.7, "Água deslizando sobre almofadas de musgo."),
    (60, "Cachoeira Petrificada", "Terraces", 80, 842, 285, 0, 0, ANY, [], 0.6, "Uma queda de água transformada em pedra branca."),
    (381, "Poço de Lama Multicolorida", "Terraces", 70, 829, 822, 0, 275, VOLC + ARID, ["Air"], 0.7, "Lama cinza, branca, vermelha e amarela borbulhando."),
    (376, "Lago Turquesa e Enxofre Amarelo", "Terraces", 90, 823, 292, 0, 274, ACID + VOLC, ["Air"], 1.0, "Degraus amarelo-esverdeados de onde escorre ácido."),
    # A10 Fendas e cânions
    (45, "Fenda do Manto", "Fissure", 160, 1, 184, 0, 273, VOLC, [], 1.4, "Abismo estreito com o brilho laranja do magma no fundo."),
    (50, "Garganta de Obsidiana", "Fissure", 140, 184, 1, 0, 0, VOLC, [], 1.0, "Cânion em vidro vulcânico negro que reflete o céu."),
    (54, "Labirinto de Fendas Tectônicas", "Fissure", 150, 278, 279, 0, 0, ROCKY, [], 1.0, "Corredores estreitos onde o sol nunca toca o fundo."),
    (193, "Cânion de Sombra Eterna", "Fissure", 160, 279, 1, 0, 0, ROCKY + COLD, [], 0.8, "Uma fenda tão funda que a luz direta nunca chega ao fundo."),
    (429, "Garganta de Quartzo Rosa e Ouro", "Fissure", 110, 837, 839, 0, 0, ROCKY, [], 0.6, "Paredes rosadas atravessadas por veios de pirita."),
    (437, "Fenda de Lápis-Lazúli", "Fissure", 110, 834, 839, 0, 0, ROCKY, [], 0.6, "Rocha azul-ultramarino salpicada de ouro como céu estrelado."),
    (158, "Fenda de Pirita Dourada", "Fissure", 100, 289, 839, 0, 0, ["MetallicWorld", "VolcanicWorld"], [], 0.8, "Paredes cravejadas de cubos dourados."),
    (355, "Fenda de Labradorita", "Fissure", 110, 840, 1, 0, 0, ROCKY, [], 0.6, "Rocha escura que acende em flashes azuis e dourados."),
    (373, "Fenda de Mármore Verde", "Fissure", 100, 841, 285, 0, 0, ROCKY, [], 0.5, "Mármore verde-esmeralda com veios brancos."),
    (273, "Fenda de Mármore Rosa", "Fissure", 100, 837, 839, 0, 0, ROCKY, [], 0.5, "Pedra rosada polida pela água com veios dourados."),
    (150, "Garganta de Mármore Branco", "Fissure", 110, 285, 284, 0, 270, LIFE, ["Air"], 0.7, "Cânion de mármore puro com água cristalina no fundo."),
    (97, "Cânion do Eco Infinito", "Fissure", 170, 282, 288, 0, 0, ARID, [], 0.8, "Paredes paralelas lisas que repetem qualquer som."),
    (246, "Cânion de Arenito Ondulado", "Fissure", 120, 847, 829, 0, 0, ARID, [], 1.0, "Rocha laranja esculpida pelo vento em curvas hipnóticas."),
    (558, "Fenda do Magma Sangrento", "Fissure", 120, 184, 1, 0, 273, VOLC, ["Flesh"], 0.8, "Lava viscosa e escura escorrendo como sangue."),
    (566, "Cânion de Argila Rachada", "Fissure", 120, 829, 26, 0, 0, ARID, [], 0.7, "Labirinto de fendas em solo cinzento estéril."),
    (542, "Fenda das Larvas Cegas", "Fissure", 90, 803, 804, 0, 0, ANY, ["Flesh"], 0.8, "Rachadura funda onde massas brancas se contorcem."),
    (573, "Fenda de Quartzo Sangrento", "Fissure", 100, 822, 846, 0, 0, ["MetallicWorld"], [], 0.8, "Cristais manchados de vermelho por ferro."),
    (487, "Desfiladeiro da Luz Líquida", "Fissure", 120, 846, 829, 0, 0, ARID, [], 0.7, "Pedra vermelha polida que irradia luz ao meio-dia."),
    (591, "Cânion do Vento Uivante", "Fissure", 140, 279, 1, 0, 0, ROCKY + COLD, [], 0.6, "Fenda estreita onde o ar comprimido geme."),
    (255, "Fenda de Obsidiana Arco-Íris", "Fissure", 100, 184, 840, 0, 0, VOLC, [], 0.7, "Vidro vulcânico com faixas iridescentes."),
    (380, "Fenda de Gelo com Rio de Degelo", "Fissure", 130, 824, 825, 0, 0, COLD, [], 1.0, "Geleira cortada por um rio azul-elétrico de degelo."),
    # A12 Feixes de cristais gigantes
    (248, "Planalto de Quartzo Esfumaçado", "CrystalBeams", 70, 294, 826, 0, 0, ROCKY, [], 0.6, "Pontas gigantes de cristal escuro em ângulos caóticos."),
    (688, "Floresta de Cristais de Bismuto", "CrystalBeams", 50, 297, 839, 0, 0, ["MetallicWorld", "VolcanicWorld"], [], 0.8, "Metais puros cristalizados em escadas iridescentes."),
    (19, "Muralha de Espinhos Cristalinos", "CrystalBeams", 60, 831, 294, 0, 0, ARID, [], 0.8, "Agulhas de sílica pura impenetráveis."),
    (166, "Poço de Turmalina Negra", "CrystalBeams", 50, 843, 285, 0, 0, ROCKY, [], 0.6, "Cristais estriados negros atravessando quartzo branco."),
    (450, "Turmalina Melancia", "CrystalBeams", 50, 837, 833, 0, 0, ROCKY, [], 0.5, "Núcleo rosa-rubi envolto por borda verde-esmeralda."),
    (59, "Planalto de Quartzo Rosa", "CrystalBeams", 70, 837, 285, 0, 0, ROCKY, [], 0.7, "Rocha translúcida que brilha ao pôr do sol."),
    (348, "Planalto de Quartzo Azul", "CrystalBeams", 70, 845, 844, 0, 0, ROCKY + COLD, [], 0.6, "Veios azul-anil que tingem as montanhas."),
    (271, "Cristais de Quartzo Fantasma", "CrystalBeams", 50, 134, 294, 0, 0, ROCKY, [], 0.5, "Cristais transparentes com silhuetas de outros dentro."),
    (347, "Espadas de Gipsita", "CrystalBeams", 60, 831, 287, 0, 0, ARID, [], 0.7, "Lâminas finas de cristal transparente em todos os ângulos."),
    (114, "Campo de Esporos de Vidro", "CrystalBeams", 50, 134, 821, 0, 0, LIFE, ["Living"], 0.6, "Esqueletos vegetais translúcidos que tilintam ao vento."),
    (64, "Brecha de Diamante", "CrystalBeams", 60, 291, 134, 0, 0, VOLC + ROCKY, [], 0.5, "Rochas azuladas e cristais incrustados de um tubo antigo."),
    # A19 Campos de esferas
    (49, "Campo de Esferas de Pedra", "Spheres", 110, 278, 289, 0, 0, ROCKY, [], 1.0, "Bolas de rocha perfeitas espalhadas pela planície."),
    (151, "Campo de Bombas Vulcânicas", "Spheres", 100, 24, 184, 0, 0, VOLC, [], 1.0, "Pedras em gota lançadas líquidas por erupções antigas."),
    (131, "Ilha de Ovos Petrificados", "Spheres", 70, 284, 285, 0, 0, LIFE + ARID, [], 0.7, "Ninhos fossilizados com esferas de pedra perfeitas."),
    (366, "Deserto de Nódulos de Ágata", "Spheres", 100, 288, 830, 0, 0, ARID, [], 0.8, "Pedras rugosas que escondem estrelas de cristal dentro."),
    (202, "Planície de Bolas de Musgo", "Spheres", 90, 133, 28, 0, 0, LIFE, ["Living"], 0.8, "Esferas de musgo aveludado que rolam com as estações."),
    (261, "Planície de Concreções de Septária", "Spheres", 100, 829, 284, 0, 0, ARID, [], 0.7, "Pedras partidas com estrelas de calcita amarela."),
    (398, "Praia de Seixos de Basalto Perfeitos", "Spheres", 80, 1, 24, 0, 0, ["OceanIceWorld", "VolcanicWorld"], [], 0.7, "Ovais negros polidos pelas ondas."),
    (396, "Campo de Pedras de Gelo Roladas", "Spheres", 90, 824, 825, 0, 0, COLD, [], 1.0, "Milhares de esferas perfeitas de gelo."),
    (238, "Monte de Pérolas de Caverna", "Spheres", 60, 284, 285, 0, 0, LIFE + ROCKY, [], 0.6, "Bolinhas calcárias perfeitas soltas no chão."),
    (352, "Lágrimas de Vidro Vulcânico", "Spheres", 80, 184, 829, 0, 0, VOLC, [], 0.7, "Gotas de vidro dourado espalhadas pelo vento."),
    (144, "Deserto de Coprólitos", "Spheres", 90, 829, 822, 0, 0, ARID + LIFE, [], 0.5, "Pedras polidas e coloridas de megafauna antiga."),
    (529, "Penhasco das Crisálidas Pulsantes", "Spheres", 70, 803, 804, 0, 0, ANY, ["Flesh"], 0.8, "Casulos cinzentos translúcidos que batem como corações."),
    (444, "Gruta das Pérolas de Cristal", "Spheres", 60, 134, 285, 0, 0, ROCKY, [], 0.5, "Esferas de quartzo leitoso em ninhos de pedra."),
    # A21 Dunas monumentais
    (62, "Dunas Cantantes", "Dune", 170, 282, 829, 0, 0, ARID, [], 1.4, "Montanhas de areia fina que soam como órgão."),
    (196, "Dunas Estreladas", "Dune", 160, 829, 282, 0, 0, ARID, [], 1.0, "Dunas gigantes moldadas por ventos que mudam de direção."),
    (357, "Praia de Areia de Cristal", "Dune", 110, 285, 287, 0, 0, ARID + LIFE, [], 0.7, "Grãos brancos e finos que rangem sob os passos."),
    (162, "Praia de Areia Verde", "Dune", 100, 291, 1, 0, 0, VOLC + ["OceanIceWorld"], [], 0.8, "Areia verde-oliva de cristais de olivina."),
    (163, "Praia de Areia Roxa", "Dune", 100, 288, 832, 0, 0, ROCKY, [], 0.6, "Areia tingida de violeta por granadas trituradas."),
    (257, "Praia de Areia Magnética Negra", "Dune", 100, 827, 299, 0, 0, VOLC + ["MetallicWorld"], [], 0.8, "Areia de magnetita em ondas metálicas."),
    (637, "Mar de Poeira Líquida", "Dune", 150, 829, 282, 0, 0, ARID, [], 0.6, "Areia ultrafina que borbulha como água."),
    (683, "Deserto de Areia Piezoelétrica", "Dune", 130, 282, 838, 0, 0, ARID, [], 0.6, "Dunas de quartzo que soltam faíscas ao vento."),
    (168, "Deserto de Rosas do Deserto", "Dune", 110, 287, 282, 0, 0, ARID, [], 0.7, "Cristais de gipsita como pétalas de rosas gigantes."),
]
