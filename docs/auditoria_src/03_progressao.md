---

# CAPÍTULO 3 — PROGRESSÃO E ECONOMIA

## 3.1 As quatro fases entregues

| Fase | Entrega | Estado | Onde vive |
|---|---|---|---|
| P1 | 41 elementos como itens, extração por mineração, scanner geofísico | Feita | `fabrication.rs`, `window/mining.rs` |
| P2 | Impressora Fab-Core Mk I–IV, 21 componentes, cabeçotes | Feita | `fabrication.rs`, `game.rs` |
| P3 | 11 estações, 16 materiais, receitas substituídas | Feita | `fabrication.rs`, `crafting.rs` |
| P4 | 6 trajes Mark, 5 perigos, dano progressivo | Feita | `equipment.rs`, `environment.rs` |
| P5 | Ferramentas Mark I–VI e drone auxiliar | Pendente | — |
| P6 | Nave que cresce, módulos visíveis, bancadas a bordo | Pendente | — |

A ambição é grande e a execução técnica é sólida. O problema é de **ritmo e clareza**, não de código.

## 3.2 P1 — Elementos

**Como funciona:**
- Minerar um bloco natural solta de 2 a 3 unidades de elementos, além do bloco.
- O sorteio usa a composição real da rocha (`geochemistry::assay`), que depende do planeta, da profundidade e da posição.
- O peso de cada elemento é `fração^0,55`, para traços raros aparecerem de vez em quando.
- Minérios somam o próprio metal: cobre, estanho, ouro, carvão e ferro.
- Recursos exclusivos da v8 também entram: quartzo → Si, fluorita → Ca/F, bismuto → Bi, vidro radioativo → U/Th, nódulos → Mn/Ni/Co/Cu.
- Blocos colocados pelo jogador não rendem elementos (anti-farm).
- O scanner geofísico mostra a composição da rocha sob os pés.

**O que está bom:** a ideia é excelente e cientificamente coerente. O jogador aprende que granito, basalto e gelo têm química diferente. O anti-farm é necessário e está bem resolvido.

**O que está fraco:**
- **Feedback:** o jogador vê "Ferro (Fe) ×2" no chão, mas não vê a composição da rocha sem o scanner. A ligação entre "minerei basalto" e "ganhei magnésio" não é óbvia.
- **Acúmulo:** 41 elementos, cada um um item, com pilha de 64. O inventário de 36 slots não foi feito para isso.
- **Uso:** 29 elementos têm receita exata; 12 não têm (He, Na, P, Cl, K, Ca, Mn, Zn, Ag, Bi, Th, U). Alguns ainda servem como família genérica, mas o jogador não sabe quais.
- **Raridade:** não há uma forma de mirar um elemento. Se o jogador precisa de ródio para o Mark V, ele minera e torce.
- **Gases:** O e N não são coletáveis; H e He vêm de gelo e regolito irradiado. Isso é uma escolha, mas o jogador que espera "coletar oxigênio" estranha.

**Recomendação:** criar um **Caderno de Elementos** (ou uma aba no scanner) que mostre, para cada elemento:
- onde é comum (tipos de rocha/planeta);
- para que serve (receitas);
- quanto o jogador tem;
- se é raro, incomum ou comum.

Isso resolve a sensação de "lixo" sem mudar a química.

## 3.3 P2 — A impressora Fab-Core

**Como funciona:**
- A impressora só funciona a bordo da nave-mãe.
- O nível de crafting a bordo é `10 + Mk − 1`.
- 18 componentes + 3 cabeçotes.
- Cabeçotes Mk II, III e IV são impressos no nível anterior e se instalam sozinhos ao serem impressos.
- O nível fica salvo em `Progress.fab_core`; saves antigos começam em Mk I.

**Componentes por nível:**

| Mk | Componentes |
|---|---|
| I | Filamento polimérico, carcaça de ferramenta, bobina de cobre, bateria simples, estrutura de bancada |
| II | Carcaça de alumínio, placa de circuito, bateria de íon-lítio, válvulas seladas, módulo de bancada |
| III | Chassi de liga, motor elétrico, sensor espectrográfico, filamento térmico |
| IV | Bobina supercondutora, câmara de reação, núcleo de energia, módulo pressurizado |

**O que está bom:** a progressão Mk I → IV é clara e cada nível tem uma função. Os cabeçotes são uma boa ideia: o jogador sente que a impressora "cresce" com ele.

**O que está fraco:**
- **A nave é o único lugar onde a impressora funciona.** O jogador precisa voltar à nave para cada componente, mesmo que esteja com uma base montada no planeta.
- **Não há fila de impressão.** Cada componente é um clique; cadeias longas (Mark V) exigem dezenas de cliques.
- **Não há custo de tempo.** A impressão é instantânea, o que tira o peso da infraestrutura.
- **Não há visual da impressora.** O jogador abre um menu; não vê a máquina trabalhando.
- **Cabeçote desperdiçado:** se o jogador imprime um cabeçote de nível igual ou inferior, ele é consumido sem efeito.

**Recomendação:** transformar a impressora em uma estação física com fila, tempo e visual. Mesmo que o tempo seja curto (5–30 s), ele dá peso e permite que o jogador faça outra coisa enquanto espera.

## 3.4 P3 — Bancadas e materiais

**As 11 estações:**

| Código | Estação | Bloco | Feita em | Receitas |
|---|---|---|---|---|
| 1 | Mochila | — | — | 84 |
| 2 | Bancada de Montagem | 139 | Mochila | 15 |
| 3 | Forja de Ligas | 800 | Montagem | 11 |
| 20 | Bancada Química | 809 | Montagem | 3 |
| 21 | Estação de Trajes e Exoesqueleto | 810 | Montagem | 12 |
| 22 | Bancada de Eletrônica e Robótica | 811 | Forja | 2 |
| 23 | Refinaria Química | 812 | Eletrônica | 3 |
| 24 | Fabricador de Superligas e Compósitos | 813 | Forja | 10 |
| 25 | Laboratório de Energia e Isótopos | 814 | Superligas | 3 |
| 26 | Engenharia de Salvamento e Salto | 815 | Superligas | 2 |
| 27 | Fabricador Mestre de Fronteira | 816 | Salvamento | 3 |
| 10–13 | Impressora Fab-Core Mk I–IV | — | Nave | 21 |

**Regras de acesso:**
- A mochila sempre funciona.
- A Forja de Ligas também cobre a Montagem.
- O Fabricador Mestre cobre todas as bancadas.
- A impressora cobre só o seu nível e abaixo.
- A nave-mãe não libera mais receitas de bancada.

**Os 16 materiais:**

| Material | Onde | Ingredientes principais |
|---|---|---|
| Liga Al-Mg | Química | Al + Mg |
| Resina epóxi | Química | C + H + filamento |
| Ácido sulfúrico | Química | S + água |
| Aço inoxidável | Forja | Fe + Cr + Ni |
| Liga de titânio | Forja | Ti + Al + V |
| Cerâmica refratária | Forja | Zr + Si + Al |
| Superliga Ni-Cr-Ti | Superligas | Ni + Cr + Ti + Co |
| Compósito de carbono | Superligas | C + epóxi |
| Ímã de neodímio | Superligas | Nd + Fe + B |
| Vidro óptico | Superligas | Si + B + vidro |
| Supercondutor | Isótopos | Nb + Ti |
| Blindagem antirradiação | Isótopos | Pb + B |
| Combustível de alta energia | Isótopos | radioativo + H |
| Circuito de precisão | Salvamento | placa + Au + Pd |
| Superliga de platinoides | Mestre | Pt + Ir + Os + Rh |
| Compósito exótico | Mestre | superliga + carbono + ímã |

**O que está bom:** a árvore é coerente e cada bancada tem uma personalidade. A ideia de especialização (em vez de "nível maior libera tudo") é mais interessante e mais difícil de equilibrar, mas vale a pena.

**O que está fraco:**
- **A cadeia é longa e opaca.** O jogador não vê "para chegar ao Mark V, faltam 7 componentes e 3 bancadas". Ele vê uma lista de receitas.
- **As bancadas novas exigem componentes de níveis altos.** A Refinaria exige módulo pressurizado (Mk IV); o Laboratório exige núcleo de energia (Mk IV); o Mestre exige Ir e Os. Isso está correto, mas não é comunicado.
- **A Estação de Trajes tem 12 receitas, mas só 6 são trajes.** As outras 6 são peças antigas (302–308), algumas delas pouco úteis.
- **A Forja de Ligas tem 11 receitas, mas a maioria é de materiais.** Ferramentas de aço são só 4.
- **O Mestre tem só 3 receitas.** O ápice da progressão é uma bancada que faz três coisas: PGM, compósito exótico e Mark V. Isso é anticlimático.

**Recomendação:** dar ao Mestre um papel mais amplo: ele deveria ser a única bancada capaz de fazer **componentes de precisão** e **módulos de nave**, não só três receitas. Ou então transformá-lo em uma bancada de "projetos" que desbloqueia a P5/P6.

## 3.5 O grafo de receitas em números

| Estação | Receitas | Observação |
|---|---|---|
| Mochila | 84 | 46+ são cozinha e construção; ainda é muita coisa para um menu inicial |
| Montagem | 15 | Ferramentas de bronze, bancadas químicas/trajes, forja, Mark 0 |
| Trajes | 12 | 6 Mark + 6 peças antigas |
| Forja | 11 | Aço, titânio, refratária, ferramentas, lança, escudo |
| Superligas | 10 | Materiais e ferramentas de cristal |
| Impressora Mk I | 6 | Componentes básicos |
| Impressora Mk II | 6 | Alumínio, circuitos, baterias, válvulas |
| Impressora Mk III | 5 | Chassi, motor, sensor, filamento, cabeçote |
| Impressora Mk IV | 4 | Supercondutor, câmara, núcleo, módulo |
| Química | 3 | Al-Mg, epóxi, ácido |
| Isótopos | 3 | Supercondutor, blindagem, combustível |
| Mestre | 3 | PGM, exótico, Mark V |
| Eletrônica | 2 | Bancada de refinaria, disparador |
| Salvamento | 2 | Bancada de isótopos, circuito de precisão |

**Resultados distintos:** 165 (uma receita, o kit médico, tem duas variantes).  
**Itens sem receita:** 435, dos quais 385 também não são ingrediente exato. A maioria são blocos de mundo, comida colhida e sementes.  
**Itens mais usados como ingrediente exato:** lingote de bronze (25), tábuas (20), ferro (19), válvulas seladas (17), cristal lapidável (16), filamento (14), alumínio (14), aço inoxidável (14), liga de titânio (14), placa de circuito (13).

**Leitura:** a economia tem dois centros de gravidade:
1. **Bronze/tábuas/ferro** — a base clássica, usada em quase tudo.
2. **Válvulas, filamento, placas, ligas** — a base industrial, usada nas bancadas e trajes.

O jogador passa a vida alternando entre os dois. Isso é bom para a fantasia de "construir a infraestrutura", mas ruim para o inventário: ele precisa manter estoques dos dois mundos.

## 3.6 Elementos sem uso exato

Dos 41 elementos, 29 aparecem em receitas exatas. Os 12 restantes:

| Elemento | ID | Situação |
|---|---|---|
| Hélio (He) | 311 | Nenhuma receita exata; família Ice |
| Sódio (Na) | 316 | Nenhuma receita exata; família Sediment |
| Fósforo (P) | 320 | Nenhuma receita exata; família Sediment |
| Cloro (Cl) | 322 | Nenhuma receita exata; família Sediment |
| Potássio (K) | 323 | Nenhuma receita exata; família Sediment |
| Cálcio (Ca) | 324 | Nenhuma receita exata; família Sediment |
| Manganês (Mn) | 328 | Nenhuma receita exata; família Metal |
| Zinco (Zn) | 333 | Nenhuma receita exata; família Metal |
| Prata (Ag) | 338 | Nenhuma receita exata; família Metal |
| Bismuto (Bi) | 347 | Nenhuma receita exata; família Metal |
| Tório (Th) | 348 | Nenhuma receita exata; família Radioactive |
| Urânio (U) | 349 | Nenhuma receita exata; família Radioactive |

**Nuance:** alguns desses elementos podem satisfazer ingredientes de família (por exemplo, U e Th contam como "radioativo" no núcleo de energia). Mas o jogador não tem como saber disso, e a maioria não tem uso dedicado.

**Recomendação:** dar a cada um uma receita ou um efeito:
- **He:** gás de pressurização / solda fria / isolamento criogênico.
- **Na:** sal / eletrólito / vidro.
- **P:** fertilizante / fósforo / biolâmpada.
- **Cl:** ácido clorídrico / PVC / purificação de água.
- **K:** fertilizante / pólvora / células.
- **Ca:** cimento / ossos / cerâmica.
- **Mn:** aço-manganês / baterias.
- **Zn:** galvanização / latão.
- **Ag:** contatos elétricos / espelhos / antimicrobiano.
- **Bi:** termopares / ligas de baixo ponto de fusão.
- **Th/U:** combustível nuclear / blindagem / RTG.

Isso não exige novas mecânicas; só novas receitas nos bancos existentes.

## 3.7 Custos e gargalos

**Mark V:**
- 2× Superliga de platinoides (cada: 1 Pt + 1 Ir + 1 Os + 1 Rh)
- 2× Compósito exótico (cada: 1 superliga + 1 compósito de carbono + 1 ímã)
- 1× Núcleo de energia (2 baterias de lítio + 1 radioativo)

**Fabricador Mestre:**
- 2× Núcleo de energia
- 2× Câmara de reação
- 2× Supercondutor
- 2× Circuito de precisão
- 2× Ir
- 2× Os

**Gargalos identificados:**
- **Pt, Ir, Os, Rh:** não têm caminho garantido. Só aparecem como traços na química. O jogador pode minerar durante horas sem ver um.
- **Pd, Au:** o circuito de precisão exige ambos; o ouro é comum, o paládio não.
- **Nb:** o supercondutor exige nióbio; é um elemento de traço.
- **Nd:** o ímã exige neodímio; também é traço.
- **W, Mo:** a câmara de reação exige tungstênio e molibdênio; são traços.
- **Cr, Ni:** o aço inoxidável e a superliga exigem ambos; são mais comuns, mas ainda dependem de rocha máfica.
- **Ti, V, Zr:** a liga de titânio e a refratária exigem traços.

**O que isso significa:** o fim da progressão é uma loteria geológica. O jogador que teve azar no planeta inicial pode precisar visitar cinco mundos para achar platina. Isso não é necessariamente ruim — é uma razão para explorar —, mas precisa ser **planejável**.

**Recomendação:** criar um **mapa de traços** no scanner orbital:
- Cada planeta mostra os elementos prováveis (não garantidos).
- O scanner geofísico mostra a concentração local.
- Meteoritos e nódulos têm composições garantidas.
- O jogador pode plantar uma sonda para amostrar uma região.

## 3.8 Inventário: a conta que não fecha

- 36 slots, pilha de 64.
- 41 elementos + 21 componentes + 16 materiais = 78 tipos.
- Se o jogador mantiver uma pilha de cada, precisa de 78 slots.
- Além disso: ferramentas (9+), traje (6), comida (várias), blocos de construção (várias), sementes (42), códices (8), relíquias (4).

**Conclusão:** o inventário não comporta a economia que o jogo criou. O jogador é forçado a escolher entre carregar material ou equipamento, e a volta à nave se torna uma necessidade constante.

**Soluções possíveis:**
1. **Baú de amostras na nave** (P1): um contêiner dedicado a elementos, com 41 slots virtuais e pilha de 999.
2. **Pilhas maiores para elementos** (P1): 256 ou 999 por pilha, como minérios em outros jogos.
3. **Mochila de expedição** (P2): um item equipável que adiciona 12 slots só para recursos.
4. **Coletores no campo** (P2): o jogador deixa um baú no planeta e volta depois.
5. **Filtro por família** (P1): a interface mostra "metais", "sedimentos", "radioativos", não 41 nomes.

A opção 1 é a mais simples e a que mais resolve.

## 3.9 P5 e P6: o que vem depois

**P5 — Ferramentas Mark I–VI e drone auxiliar:**
- Ferramentas com nível, velocidade, durabilidade e efeito por Mark.
- Drone que coleta, ilumina ou transporta.
- Hoje as ferramentas são 500–523, com nomes genéricos (pedra, bronze, aço, cristal). A P5 deve dar nomes, visuais e efeitos por Mark.
- **Risco:** se as ferramentas Mark forem só "mais dano", a P5 é uma atualização de números. O drone é a parte interessante: ele muda o loop.

**P6 — A nave cresce:**
- Módulos visíveis, bancadas a bordo, talvez novos compartimentos.
- Hoje a nave-mãe é um casco com corredor e impressora. A P6 deve transformá-la em base.
- **Risco:** a nave é o lugar mais visitado do jogo; qualquer mudança precisa preservar saves e a sensação de escala.

**Recomendação de ordem:** P5 antes de P6. O drone e as ferramentas mudam o loop de coleta, que é o gargalo atual. A nave cresce depois, quando houver o que colocar nela.

## 3.10 Veredito do capítulo

A progressão P1–P4 é a parte mais original do jogo e a que mais sofre com a falta de costura. A árvore é coerente, os materiais são plausíveis e os trajes Mark são uma boa solução para perigos. Mas o jogador não é convidado a entrar nela: a Vesper ensina a progressão antiga, a campanha ignora a nova, o inventário não comporta os materiais e os elementos raros não têm caminho garantido.

**As três correções de maior impacto:**
1. **Reescrever a orientação e os objetivos** para a progressão real.
2. **Dar um lar para os elementos** (baú de amostras/pilhas maiores).
3. **Ligar a campanha à progressão** (Núcleo Estelar no Mestre, caixas-pretas finais exigindo Mark III+).

Sem essas três, a P1–P4 continua sendo um jogo dentro do jogo.
