---

# CAPÍTULO 2 — MUNDOS: A WORLDGEN V8

## 2.1 O que a v8 se propôs a fazer

A v8 nasceu de um censo incômodo da v7: 5,5 planetas por sistema, 85% deles concentrados em 14 classes, duas classes (Magma e Fumarolas) que nunca apareciam e apenas 2,3% dos planetas com vida. O universo era grande, mas repetitivo. A v8 estabeleceu metas mensuráveis:

| Métrica | v7 | Meta v8 | Situação |
|---|---|---|---|
| Corpos por sistema (planetas + luas) | 5,5 | 8 ± 2 | Implementado |
| Sub-Netuno + Gigante + Abrasado + Vênus | 53% | ≤ 25% | Implementado |
| Classes que nunca aparecem | 2 | 0 | Implementado |
| Classe pousável mais rara | 1 em 290 sistemas | 1 em 40 | Implementado |
| Sistemas com 2 classes-assinatura | não medido | 100% | Implementado |
| Planetas com vida | 2,3% | 8–12% | Implementado |
| Sistemas com vida | ~12% | 50–70% | Implementado com ressalva |

O resultado é um universo mais variado e mais generoso. As classes-assinatura (Mundo de Magma, Floresta Super-Habitável, Oceano de Pedra-Pomes, Abissal de Manganês, Crepúsculo Eterno, entre outras) agora aparecem com frequência suficiente para o jogador planejar viagens em torno delas.

**O que a v8 não resolveu:** a variedade de *paisagem* aumentou, mas a variedade de *experiência* ainda depende de quão diferente é o loop em cada mundo. Pousar em um deserto de bórax e em uma salina de carbonato pode parecer a mesma coisa depois de dez minutos: minerar, encher a mochila, voltar. A worldgen entrega cenários; o design de gameplay ainda não entrega problemas distintos.

## 2.2 As oito etapas da v8

| Etapa | Entrega | Estado |
|---|---|---|
| 1 | Base, versão 8, marcador A378, snapshot v0–v7 | Feita |
| 2 | Formação, população, biosfera plena | Feita |
| 3 | Luas de gigantes e sub-Netunos | Feita |
| 4 | Ecologia mineral, feições, pontos de interesse, recursos exclusivos | Feita |
| 5 | Relevo por perfil (cânion, mesa, crateras, vulcânico, cordilheira, planície gelada) | Feita |
| 6 | Clima, céu e partículas por família | Feita |
| 7 | Benchmark e correções de chegada/globos | Feita |
| 8 | Pacote, LEIA-ME e teste do ZIP | Feita |

**Regra de ouro:** universos v0–v7 continuam idênticos. Tudo que é novo fica atrás de `formation::v8(seed)`, com o marcador `0xA378`. Essa disciplina é uma das melhores coisas do projeto e deve ser mantida em qualquer fase futura.

## 2.3 As 60 classes

As classes se organizam em sete regimes físicos:

| Regime | Exemplos | Faixa de temperatura | Pressão | O que o jogador espera |
|---|---|---|---|---|
| Temperado | Terrestre, Aquaplaneta, Floresta, Pantanal, Recifes | 0–36 °C | 0,8–1,8 atm | Vida, água, clima ameno |
| Quente | Savana, Deserto Hiperárido, Bacia Ácida, Fumarolas | 25–350 °C | 0,3–4,5 atm | Calor, escassez de água, química agressiva |
| Infernal | Magma, Venusiano, Crosta de Metais Pesados | 400–1300 °C | 0,1–95 atm | Lava, pressão, corrosão |
| Criogênico | Núcleo Criogênico, Ermo de N₂, Titã, Anã de Formaldeído | -230 a -70 °C | 0,01–12 atm | Frio extremo, gelo, metano |
| Sem ar | Lua Anortosítica, Asteroides, Planetoide de Poeira | -180 a 120 °C | ~0 atm | Vácuo, radiação, minério |
| Exótico | Quartzo, Silício Púrpura, Fluorita, Bismuto, Fulereno | 0–60 °C | 0,3–1,8 atm | Paisagem alienígena, recursos únicos |
| Gasoso | Gigante Gasoso, Sub-Netuno | -230 a 1800 °C | 100–1000 atm | Apenas órbita; sem pouso |

**Cada classe tem 3 ou 4 biomas próprios.** As classes de vida plena têm 4; as demais, 3. Isso significa que 60 classes × ~3,5 biomas = 210 combinações, e o catálogo tem 233 biomas. A conta fecha: alguns biomas são compartilhados e alguns são legados.

**O que está bom:** a identidade visual de cada classe é forte. O jogador reconhece um Mundo de Magma no horizonte, um campo de cristais de quartzo, uma planície de gelo com fraturas. O trabalho de cor, relevo e feição mineral vale a pena.

**O que falta:** uma "ficha de ameaça" no mapa. Hoje o jogador vê o nome da classe e talvez um ícone de vida, mas não vê os perigos, a temperatura, a pressão ou o traje recomendado antes de descer. A informação existe (`planet_hazards`), mas não chega à interface de navegação.

## 2.4 Biomas: 233 superfícies

Os 233 biomas se dividem em 10 classes estruturais:

| Classe de bioma | Biomas | Exemplos |
|---|---|---|
| HyperAridWorld | 34 | Dunas, yardangs, salinas, desertos de vidro |
| ExoticBiosphere | 31 | Florestas de cristal, jardins de quartzo, selvas bioluminescentes |
| TidalLockedWorld | 24 | Terminador, lado noturno, estepes de crepúsculo |
| MetallicWorld | 23 | Planícies de ferro, mesas de cobre, escarpas de hematita |
| CryoVolatileWorld | 22 | Tundras de amônia, gêiseres criogênicos, fiordes de cobalto |
| RadiationWorld | 22 | Crateras de vidro, campos de tório, ermos irradiados |
| HydrocarbonWorld | 21 | Lagos de metano, dunas de tolinas, pântanos de acetileno |
| OceanIceWorld | 20 | Mares subglaciais, recifes, plataformas de gelo |
| VolcanicWorld | 20 | Basalto, obsidiana, cinzas, lagos de lava |
| DenseAtmosphereWorld | 16 | Vênus, pântanos de cloro, atmosferas supercríticas |

**O que está bom:** cada bioma tem cor, textura, item e posição climática próprios. O catálogo é grande o suficiente para o jogador passar horas sem ver a mesma paisagem.

**O que falta:**
- **Transições:** as bordas entre biomas são ruído, não ecótonos. Não há gradiente de espécies, solo ou clima.
- **Identidade funcional:** a maioria dos biomas é decoração. O jogador minera o bloco, usa como construção e segue. Poucos têm um recurso ou uma regra própria.
- **Vida:** só 14 classes têm biosfera plena; 6 têm biosfera rala; 3 têm vida extinta; o resto é mineral. Isso é coerente com o tom, mas faz a maior parte dos planetas parecer "morta" depois de alguns minutos.

**Recomendação:** dê a cada família de bioma pelo menos uma **regra de jogo** própria. Exemplos:
- HyperArid: tempestades de poeira reduzem a visão e o scanner.
- CryoVolatile: o gelo pode ser colhido como água, mas derrete e volta a congelar.
- Hydrocarbon: lagos inflamáveis; fogo se espalha.
- Radiation: dose sobe perto de veios; precisa de abrigo.
- OceanIce: o gelo racha e abre caminho para cavernas subglaciais.
- Volcanic: lava flui e solidifica; pontes de basalto.

Sem isso, 233 biomas são 233 cenários, não 233 problemas.

## 2.5 Relevo por perfil

A v8 liga o relevo à classe do planeta:

| Perfil | Classes | O que gera |
|---|---|---|
| Cânion | 11, 28, 34, 36 | Planalto cortado por cânions de 50–72 m, com degraus |
| Mesa | 32, 35, 45 | Mesas de paredes verticais de 34–56 m, com segundo andar |
| Crateras sobrepostas | 13, 14, 15, 16, 20, 31 | Duas escalas de crateras, 22–70 m e 6–20 m |
| Vulcânico | 9, 10, 40, 43, 60 | Cones de 110–260 m com caldeira |
| Cordilheira | 47, 50 | Cristas dobradas de até 285 m |
| Planície gelada | 5, 7, 38, 59 | Relevo achatado, sulcos de fratura e domos |

**O que está bom:** o relevo é visível de longe e muda a navegação. Um cânion não é uma textura; é uma parede que você precisa contornar. O planner de chunks foi ajustado para não deixar a superfície fora da área carregada.

**O que falta:**
- **Escala:** o relevo ainda é limitado. Não há montanhas de 2 km nem fossas abissais. O limite atual é suficiente para a beta, mas não para a fantasia de "mundo".
- **Erosão:** encostas e margens são abruptas. Não há sedimentação, deltas ou praias largas.
- **Tectônica:** as províncias geológicas são manchas, não placas com bordas, falhas e cadeias alinhadas.
- **Transição de LOD:** o relevo distante pode "saltar" ao se aproximar. O micro-relevo não aparece longe.

## 2.6 Clima, céu e estações

A v8 tem clima por família:

| Clima | Onde | Efeito |
|---|---|---|
| AshFall | Vulcânicos | Cinzas, visão reduzida, cinza no ar |
| MethaneRain | Titã | Gotas lentas e alaranjadas |
| VolatileSnow | Gelados | Neve sem vento, -8 K |
| ElectricStorm | Tempestade Permanente | 85% do tempo, trovões frequentes |
| IonStorm | Radioativos | +0,2 mSv/s de dose |
| AcidRain | Úmidos hostis | Corrosão |
| CryoBlizzard | Frios | -20 K, vento, bateria |
| DustStorm | Áridos | Poeira, visão |
| Rain / Fog | Temperados vivos | Água, neblina |

**O que está bom:** cada clima tem partículas, neblina, nuvens, som e aviso da Vesper. O céu de cada classe é fixo, não sorteado, o que dá identidade.

**O que falta:**
- **Estações do ano:** não existem. A inclinação axial e a latitude não afetam o clima.
- **Transições suaves:** o tempo muda de forma discreta, às vezes brusca.
- **Relâmpagos visuais:** há som, mas não clarão.
- **Sombra do terreno no clima:** a temperatura não considera sombra de montanha ou caverna.
- **Céu orbital de vácuo:** o espaço ainda não tem tratamento próprio.

## 2.7 Ecologia mineral e pontos de interesse

A v8 adicionou 15 tipos de feição mineral em 4 famílias:

| Família | Feições |
|---|---|
| Vulcânica | Chaminé de fumarola, colunas basálticas, lago de lava, cone de escória, bomba vulcânica |
| Gelada | Gêiser, penitentes, agulha de gelo, lago congelado/metano/amônia/ácido |
| Desértica | Duna, yardang, mesa, rocha-cogumelo |
| Cristalina | Aglomerado de cristais, agulha de cristal |
| Metálica | Veio exposto de minério |
| Radiação/sem ar | Cratera de impacto com vidro radioativo |
| Hidrocarboneto | Poço de piche |
| Abissal | Campo de nódulos de manganês |

**Pontos de interesse:** meteoritos com minério de outro mundo, destroços do Comboio Alvorada e sondas antigas com farol e baú. Aparecem numa grade esparsa de 320 m.

**Recursos exclusivos:** quartzo prismático (17), silício púrpura (18), fluorita luminosa (25), bismuto iridescente (20), vidro de impacto radioativo (16) e nódulo de manganês (24). Eles brilham, têm textura própria e entram nas famílias de crafting — **mas ainda não têm receitas exclusivas**. Esse é o maior fio solto da v8.

**Recomendação:** cada recurso exclusivo deveria ser a chave de uma receita de prestígio:
- Quartzo prismático → vidro óptico de qualidade superior / lente de precisão.
- Silício púrpura → circuito de alta precisão / célula fotovoltaica.
- Fluorita → filamento térmico / laser de mineração.
- Bismuto → ímã de alto gradiente / trocador de calor.
- Vidro radioativo → blindagem ativa / detector de dose.
- Nódulo de manganês → bateria de estado sólido / catalisador.

Isso transforma "mais um bloco bonito" em "um motivo para pousar naquele mundo".

## 2.8 Cavernas e hidrologia

**Cavernas:** 5 biomas (Karst, Gruta Bioluminescente, Geodo de Cristal, Câmara de Magma, Cripto-caverna), redes de várias arquiteturas, bocas em encostas, espeleotemas e ruínas enterradas. A v7 já tinha isso; a v8 não mudou o núcleo.

**O que falta (pendência antiga):**
- Grandes salões estilo "cheese cave".
- Túneis longos e conectados estilo "spaghetti".
- Aquíferos e lagos subterrâneos com nível próprio.
- Rios subterrâneos ligados à hidrologia da superfície.
- Túneis finos "noodle".
- Cavernas no LOD distante (bocas em penhascos ficam invisíveis).
- Iluminação real nas profundezas.

**Hidrologia:** córregos limitados a 24 trechos ou 900 m numa grade de 32 m; lagoas de cabeceira; sem rios continentais, sem caminho garantido até o mar, sem vazão acumulada, sem cachoeiras, sem deltas. A água não congela nem evapora.

**Recomendação:** tratar cavernas e rios como um sistema único. Um rio que nasce numa caverna, atravessa um aquífero e sai numa cachoeira na encosta vale mais do que dez biomas novos.

## 2.9 Estruturas, ruínas e maravilhas

**Ruínas (7 tipos):** Abrigo, Laboratório, Destroço, Bunker, Cidade em Ruínas, Cofre de Comando, Torre de Relé.

**Maravilhas (10 tipos):** Árvore Colossal, Catedral Ortodoxa, Catedral Católica, Catedral Protestante, Templo de Baal, Vila Kobold, Vila Goblin, Vila Gnomo, Vila Fada, Vila Teriantropo.

**O que está bom:** a variedade é grande e o tom é coerente. As catedrais, os zigurates e as vilas dão ao universo uma história reconhecível. As caixas-pretas e os códices dão razão para explorar.

**O que falta:**
- **Sistema de peças encaixáveis:** cada estrutura é construída por código próprio, o que limita a variedade e dificulta adicionar novas.
- **Reserva de espaço:** as estruturas não reservam terreno; a SSTO desvia para clareiras, mas pode pousar em cima de uma ruína.
- **Interior:** muitas estruturas são fachadas; poucas têm salas internas memoráveis.
- **Consequência:** destruir uma vila ou uma catedral não muda nada no mundo. Não há reputação, medo ou comércio persistente.
- **Repetição:** as mesmas plantas aparecem em planetas diferentes, com pouca variação.

**Recomendação:** antes de adicionar mais tipos, aprofunde três: uma ruína com puzzle de energia, uma catedral com cripta e chefe, uma vila com comércio e missão. Profundidade vence quantidade.

## 2.10 Perigos planetários (P4)

Cada planeta tem cinco níveis de perigo, de 0 a 5:

| Perigo | Fonte | Como o jogador vê |
|---|---|---|
| Calor | Temperatura da superfície | Termômetro, dano, bateria |
| Frio | Temperatura da superfície | Termômetro, dano, bateria |
| Pressão | Atmosfera (vácuo = 2; densa até 5) | Dano, bateria |
| Radiação | Classe, vácuo, tempestades iônicas | Dose acumulada, dano |
| Corrosão | Classe, chuva ácida, carne | Dano, bateria |

**O que está bom:** o sistema é simples de entender (Mark N protege até N), progressivo (nunca bloqueia o pouso) e verificável (a Vesper avisa). A decisão de não bloquear o pouso foi acertada.

**O que falta:**
- **HUD de perigo:** o jogador não vê os cinco níveis nem a proteção atual em um lugar só.
- **Aviso antes do pouso:** o mapa não mostra "Mark recomendado".
- **Feedback de dano:** o dano progressivo é lento; o jogador pode não perceber que está perdendo vida.
- **Traje como item:** trocar de Mark exige abrir o inventário; não há comparação lado a lado.
- **Acessórios:** o efeito de capacete, refrigeração e escudo não aparece na interface de forma clara.

## 2.11 O que eu faria primeiro nos mundos

1. **Ficha de ameaça no mapa** (P1, M): classe, temperatura, pressão, cinco perigos, Mark recomendado, recursos exclusivos.
2. **Receitas para os seis recursos exclusivos** (P1, M): cada um vira um componente de prestígio.
3. **Uma regra de jogo por família de bioma** (P2, L): poeira, gelo, metano, radiação, lava.
4. **Rios continentais e cavernas grandes** (P2, XL): a pendência mais antiga e a que mais muda a sensação de mundo.
5. **Reserva de terreno para estruturas** (P2, M): evita pousos em cima de ruínas e melhora a leitura do horizonte.
6. **Transições de bioma** (P3, L): ecótonos com gradiente de solo e vegetação.
7. **Estações do ano e clima suave** (P3, L): se o jogo quiser sessões longas no mesmo planeta.

## 2.12 Veredito do capítulo

A worldgen é o maior ativo técnico e artístico do jogo. A v8 cumpriu as metas que se propôs e criou um universo visualmente variado, determinístico e compatível com saves antigos. O que falta não é mais variedade de cenário: é **variedade de consequência**. Os mundos precisam cobrar do jogador de formas diferentes, e os recursos exclusivos precisam ser a chave dessa cobrança. Hoje, 233 biomas são um museu; o próximo passo é transformá-los em 233 problemas.
