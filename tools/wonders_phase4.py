"""Phase 4 wonders (water, fire and ice). Imported by gen_wonders.py.

Shapes: VentField (main cone, accent crust; liquid in the vents),
SpecialLake (main floor, accent shore/rafts/polygon cracks; liquid or dry),
Penitentes (main blade, accent tip; id 186 = hollow ice towers),
LavaTube (main wall, accent floor and icicles), Meteorite (main boulder,
accent bands; impact glass in the bowl).

Liquids: 270 água · 271 metano-etano · 272 nitrogênio · 273 lava
274 ácido · 275 salmoura · 276 enxofre fundido · 277 amônia.
"""

ARID = ["HyperAridWorld", "TidalLockedWorld"]
LIFE = ["ExoticBiosphere", "HyperAridWorld", "TidalLockedWorld", "OceanIceWorld"]
VOLC = ["VolcanicWorld"]
COLD = ["CryoVolatileWorld", "OceanIceWorld"]
DENSE = ["DenseAtmosphereWorld"]

W4 = [
    # A17 Gêiseres, fumarolas e fontes de lama
    (69, "O Campo de Gêiseres Sincronizados", "VentField", 110, 821, 830, 0, 270, LIFE + COLD + VOLC, ["Air"], 1.0, "Dezenas de fontes termais que entram em erupção em sequência rítmica."),
    (74, "O Gêiser Frio de CO₂", "VentField", 60, 284, 821, 0, 270, COLD + LIFE, ["Air"], 0.7, "Uma fonte que dispara água gelada espumante pela pressão do gás."),
    (278, "O Gêiser de Lama Cinza Sincronizado", "VentField", 80, 283, 826, 0, 275, VOLC + LIFE, ["Air"], 0.8, "Bolhas gigantes de argila estouram em anéis concêntricos."),
    (284, "A Fumarola de Enxofre Azul", "VentField", 70, 292, 823, 0, 276, VOLC, [], 0.9, "Uma fenda onde gases queimam à noite em chamas azul-elétrico."),
    (572, "O Vale dos Gêiseres de Lodo Ácido", "VentField", 90, 283, 822, 0, 274, VOLC + DENSE, ["Air"], 0.8, "Fontes que disparam lama cinza quente e corrosiva em intervalos imprevisíveis."),
    (665, "O Gêiser de Nitrogênio de 8 km", "VentField", 70, 825, 826, 0, 0, ["CryoVolatileWorld"], [], 0.9, "Respiros escuros de onde plumas de nitrogênio sobem a quilômetros."),
    (197, "A Fonte Termal de Lodo Azul", "VentField", 60, 289, 844, 0, 275, VOLC + LIFE, ["Air"], 0.7, "Um poço borbulhante de argila azul-celeste entre rochas escuras."),
    (563, "O Vale das Fumarolas Asfixiantes", "VentField", 90, 288, 823, 0, 0, VOLC + DENSE, [], 0.8, "Uma depressão sem vento onde gases pesados e invisíveis se acumulam."),
    # A18 Lagos especiais
    (71, "O Lago de Soda Petrificante", "SpecialLake", 100, 842, 287, 0, 275, ARID + LIFE, ["Air"], 0.8, "Águas hiper-alcalinas espelhadas cercadas de crostas calcificadas."),
    (187, "O Lago de Cristais de Sal Flutuantes", "SpecialLake", 100, 286, 287, 0, 275, ARID, ["Air"], 0.9, "Placas finas de sal cristalizam e flutuam na superfície."),
    (258, "O Labirinto de Fendas de Dessecação Gigantes", "SpecialLake", 150, 829, 827, 0, 0, ARID, [], 1.0, "Um leito de lago rachado em polígonos de dez metros."),
    (545, "O Lago de Plâncton Vermelho", "SpecialLake", 100, 283, 822, 0, 270, LIFE, ["Living", "Air"], 0.6, "Águas densas de cor vermelho-escuro cobertas por espuma."),
    (653, "O Poço de Soda Cáustica Petrificante", "SpecialLake", 70, 288, 842, 0, 275, VOLC, ["Air"], 0.7, "Um lago vulcânico que calcifica o que toca a sua água."),
    (191, "O Lago de Bolhas Congeladas", "SpecialLake", 100, 824, 825, 0, 0, COLD, [], 0.9, "Um lago congelado com discos brancos de gás presos em camadas."),
    (290, "O Lago de Gelo Panqueca", "SpecialLake", 100, 824, 23, 0, 270, COLD, ["Air"], 0.8, "Milhares de discos redondos de gelo batendo suavemente uns nos outros."),
    (455, "O Lago das Bolhas de Gelo Peroladas", "SpecialLake", 90, 824, 287, 0, 0, COLD, [], 0.8, "Uma superfície espelhada com bolhas brancas presas no gelo."),
    (494, "A Lagoa dos Espelhos Celestes", "SpecialLake", 160, 286, 287, 0, 270, ARID + LIFE, ["Air"], 0.7, "Uma planície alagada tão calma que céu e terra se fundem."),
    (678, "O Lago de Água Super-Resfriada", "SpecialLake", 80, 824, 23, 0, 270, COLD, ["Air"], 0.6, "Uma bacia calma abaixo de zero que ainda não congelou."),
    (695, "O Lago de Salmoura em Ebulição Fria", "SpecialLake", 70, 286, 823, 0, 275, ARID, ["Air"], 0.6, "Uma piscina que ferve sob a pressão baixíssima do ar."),
    # A22 Tubos de lava e cavernas de gelo
    (56, "O Tubo de Lava Catedral", "LavaTube", 160, 1, 826, 0, 0, VOLC, [], 1.0, "Um túnel vulcânico oco com claraboias por onde a luz entra em feixes."),
    (649, "O Tubo de Lava Subterrâneo de Escala Urbana", "LavaTube", 180, 1, 299, 0, 0, VOLC + ARID, ["LowG"], 0.9, "Um túnel tão vasto que só a gravidade baixa o mantém de pé."),
    (247, "A Caverna de Gelo e Basalto", "LavaTube", 110, 1, 824, 0, 0, COLD + VOLC, [], 0.8, "Um tubo de lava antigo de pedra negra com colunas de gelo."),
    (80, "A Caverna de Sincelos Musicais", "LavaTube", 90, 824, 23, 0, 0, COLD, [], 0.8, "Milhares de pingentes de gelo que tilintam com o vento."),
    (460, "A Caverna de Sincelos de Cristal", "LavaTube", 90, 23, 294, 0, 0, COLD, [], 0.7, "Pingentes que brilham como cristal sob a luz de uma fresta."),
    (173, "A Caverna de Aragonita (Flos Ferri)", "LavaTube", 80, 284, 287, 0, 0, ARID + LIFE, [], 0.7, "Paredes cobertas de ramos brancos retorcidos como corais."),
    # A24 Meteoritos
    (632, "A Montanha de Ferro Nativo Enferrujado", "Meteorite", 150, 839, 822, 0, 0, ["MetallicWorld"], [], 0.8, "O núcleo metálico exposto de um corpo que perdeu o manto numa colisão."),
    (600, "O Horizonte da Terra Queimada", "Meteorite", 120, 298, 1, 0, 0, VOLC + ARID, [], 0.7, "Rocha vitrificada negra e crateras fumegantes depois de um impacto."),
]

# Earlier wonders that get the faithful phase-4 shape.
RESHAPE = {
    63: "SpecialLake",
    67: "SpecialLake",
    75: "SpecialLake",
    79: "SpecialLake",
    553: "SpecialLake",
    72: "Penitentes",
    186: "Penitentes",
    87: "Meteorite",
}
