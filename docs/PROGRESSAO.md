# Progressão — elementos, impressora 3D da nave, bancadas e trajes

Base: o documento "Progressão minuciosa: do recoletor de elementos à
impressora 3D da nave (estilo Starbound + hard sci-fi)".

## Decisões (21/11/2026)
1. **Elementos são itens na mochila** (um item por elemento).
2. **Traje insuficiente** causa dano e drenagem progressivos. Não há
   bloqueio de pouso.
3. **As receitas atuais serão substituídas** pela árvore nova; os itens
   existentes nos saves serão migrados.
4. **Ordem:** P1 (elementos) e P2 (impressora) primeiro.

## Fases
| Fase | Conteúdo | Estado |
|---|---|---|
| P1 | Economia de elementos | **Feita** |
| P2 | Impressora 3D Fab-Core Mk I a IV | **Feita** |
| P3 | Bancadas por tier, substituição das receitas e migração de saves | **Feita** |
| P4 | Trajes Mark 0 a V e perigo ambiental por planeta | **Feita** |
| P5 | Ferramentas Mark I a VI e drone auxiliar | **Feita** (`game/marks.rs`) |
| P6 | A nave cresce (módulos visíveis) e ligação com a campanha | Módulos **feitos** (`docs/CICLO_DE_EXPEDICAO.md`); ligação com a campanha pendente |

## P1 — Economia de elementos (`src/fabrication.rs`)
- **41 elementos como itens**, ids 310–350: H, He, Li, B, C, F, Na, Mg, Al,
  Si, P, S, Cl, K, Ca, Ti, V, Cr, Mn, Fe, Co, Ni, Cu, Zn, Zr, Nb, Mo, Pd, Ag,
  Sn, Nd, W, Os, Ir, Pt, Au, Pb, Bi, Th, U e Rh. Têm nome, símbolo, número
  atômico, família de crafting e ícone colorido pela família.
- **Minerar um bloco natural** solta de 2 a 3 unidades de elementos, além do
  próprio bloco.
  - O sorteio usa a composição real de `universe::geochemistry::assay`, que
    depende do planeta (temperatura, hidrosfera, metalicidade), da
    profundidade e da posição.
  - O peso de cada elemento é `fração^0,55`, para os traços raros aparecerem
    de vez em quando.
  - Minérios somam o próprio metal: cobre, estanho, ouro, carvão e ferro.
  - Os recursos exclusivos da v8 também entram (quartzo → Si, fluorita →
    Ca/F, bismuto → Bi, vidro radioativo → U/Th, nódulos → Mn/Ni/Co/Cu).
  - Superfícies de bioma usam a rocha hospedeira da sua família.
- **Contra repetição infinita:** blocos colocados ou recolocados pelo jogador
  (que têm registro de edição) não rendem elementos.
- **Scanner geofísico:** mostra do que é feita a rocha sob os pés, por
  exemplo "Contém: Si 31% · Al 9% · Fe 6%".

## P2 — Impressora 3D Fab-Core (`fabrication::PRINTER_RECIPES`)
- **Onde imprimir:** só a bordo da nave-mãe. O nível de crafting a bordo é
  `10 + Mk − 1`, que também cobre todas as receitas antigas até a P3.
- **Componentes** (ids 360–377):

| Mk | Componentes |
|---|---|
| I | Filamento polimérico, carcaça de ferramenta, bobina de cobre, bateria simples, estrutura de bancada |
| II | Carcaça de alumínio, placa de circuito, bateria de íon-lítio, válvulas seladas, módulo de bancada |
| III | Chassi de liga, motor elétrico, sensor espectrográfico, filamento térmico |
| IV | Bobina supercondutora, câmara de reação, núcleo de energia, módulo pressurizado |

- **Cabeçotes** Mk II, III e IV (ids 378–380): são impressos no Mk anterior e
  instalados sozinhos ao serem impressos. O nível fica salvo em
  `Progress.fab_core`, e saves antigos começam em Mk I.
- **Testes:**
  - toda receita é alcançável a partir de elementos;
  - todo elemento pedido pode ser minerado em algum bloco real;
  - o nível Mk bloqueia as receitas do nível seguinte;
  - na superfície nada é impresso.

## P3 — Bancadas especializadas (`fabrication::BENCH_RECIPES`)
- **Estações por especialidade:** `Recipe::tier` é um código de estação
  (`fabrication::station`), e `satisfies(atual, exigida)` decide o acesso.
  - Mochila: sempre disponível.
  - Forja de Ligas: também cobre a Bancada de Montagem.
  - Fabricador Mestre: cobre todas as bancadas.
  - Impressora: cobre só a impressão, do Mk instalado para baixo.
  - **A nave-mãe não libera mais as receitas de bancada.**
- **Bancadas:**

  | Tier | Bancada | Bloco | Feita em |
  |---|---|---|---|
  | 0 | Bancada de Montagem | 139 (antiga bancada) | Mochila (estrutura impressa + 2 rochas) |
  | 0 | Fornalha (Smelter) | 13 | Mochila |
  | 1 | Bancada Química | 809 | Montagem |
  | 1 | Estação de Trajes e Exoesqueleto | 810 | Montagem |
  | 2 | Forja de Ligas | 800 (antiga forja) | Montagem |
  | 2 | Eletrônica e Robótica | 811 | Forja |
  | 3 | Refinaria Química | 812 | Eletrônica |
  | 3 | Fabricador de Superligas | 813 | Forja |
  | 4 | Laboratório de Energia e Isótopos | 814 | Superligas |
  | 4 | Engenharia de Salvamento e Salto | 815 | Superligas |
  | 5 | Fabricador Mestre de Fronteira | 816 | Salvamento |

- **16 materiais complexos** (ids 381–396): liga Al-Mg, epóxi, ácido
  sulfúrico, inox, liga de titânio, cerâmica refratária, superliga, fibra de
  carbono, ímã de neodímio, vidro óptico, liga supercondutora, blindagem
  antirradiação, combustível de alta energia, circuito de precisão, superliga
  de platinoides e compósito exótico.
- **Receitas substituídas:**
  - ferramentas de bronze (Montagem), de aço (Forja) e de cristal (Superligas);
  - disparador (Eletrônica); lança e escudo (Forja);
  - as 9 peças do traje (Estação de Trajes, com materiais de vários tiers);
  - as próprias bancadas.
  
  As receitas antigas foram apagadas, e um teste garante que nenhuma voltou.
- **Saves:** não foi preciso migrar nada. Os ids de ferramentas, traje e
  blocos não mudaram, e as bancadas salvas mantêm os códigos 2 e 3, que
  continuam sendo Montagem e Forja.
- **Teste de alcançabilidade:** simula o jogo do zero, partindo de elementos
  e materiais básicos. Confirma que toda receita nova é alcançável e que o
  Fabricador Mestre pode ser construído, sem dependência circular.

## P4 — Trajes Mark 0 a V e perigo ambiental (`equipment.rs`, `environment.rs`)
- **6 trajes** (itens 410–415), vestidos no slot do peito:

  | Mark | Traje | Feito em |
  |---|---|---|
  | 0 | Macacão de Sobrevivência Leve (EVA-0) | Montagem |
  | I | Traje de Explorador Climático | Estação de Trajes (Al-Mg, epóxi) |
  | II | Traje de Reconhecimento Avançado | Estação de Trajes (titânio, refratária) |
  | III | Traje Ambiental de Expedição | Estação de Trajes (superliga, carbono) |
  | IV | Exotraje de Assalto e Radiação | Estação de Trajes (blindagem, supercondutor) |
  | V | Traje Guardião da Diáspora | Fabricador Mestre (platinoides, exótico) |

- **5 perigos por planeta**, nível 0–5 (`planet_hazards`): calor e frio pela
  temperatura real da superfície, pressão (vácuo = 2, atmosfera densa até 5),
  radiação e corrosão pela classe do planeta (mundo sem ar ≥ 2 de radiação;
  mundo de carne +1 de corrosão).
- **Proteção:** Mark N protege até o nível N em todos os perigos. Acessórios
  somam: capacete +1 pressão/corrosão, refrigeração +2 calor, escudo
  antirradiação +2 radiação (máximo 5). O antigo traje térmico (301) vale
  Mark I e não é mais fabricado.
- **Traje insuficiente nunca bloqueia o pouso:** cada nível descoberto fere
  `e·(0,06+0,03e)` de vida/s (progressivo), radiação descoberta soma dose
  (0,06·e mSv/s), e calor/frio/pressão descobertos drenam 0,02 de bateria/s
  cada. Só vale a pé, exposto; dentro da nave nada acontece.
- **Vesper avisa** qual perigo o traje não cobre e qual Mark resolve.
- **Testes:** proteção por Mark e acessórios, perigos coerentes em 300
  sistemas (vácuo, calor ≥ 900 K), sistema inicial com mundo seguro, dano
  progressivo que some com o Mark certo, aviso da Vesper.

## P4.5 — Alinhamento (28/11/2026)
- **Núcleo Estelar** (570) agora sai só no **Fabricador Mestre de
  Fronteira**: 8 lingotes de ouro + 8 cristais + 2 ligas supercondutoras + 2
  circuitos de precisão. O capítulo VI da campanha diz isso. Quem já tinha um
  Núcleo no save continua com ele.
- **Orientação da Vesper** ("Melhorar ferramentas") cita as receitas reais:
  estrutura de bancada impressa (2 filamentos + 3 Fe), Bancada de Montagem
  (estrutura + 2 rochas) e Forja de Ligas (2 estruturas + 4 lingotes de aço +
  1 casco de alumínio + 2 bobinas de cobre). Um teste falha se as receitas
  mudarem sem o texto.
- **Morte:** o farol do traje recarrega O₂, garante 60% de bateria e baixa a
  dose para no máximo 100 mSv. Antes, morrer sufocado ou irradiado fazia o
  jogador morrer de novo segundos depois. A Vesper diz a causa e o HUD aponta
  a mochila perdida até ela sumir (10 min).
- **HUD:** telemetria do traje no canto inferior esquerdo (Mark, temperatura,
  dose e cada perigo como `nível/proteção`, com ▲ quando descoberto).
- **Áudio:** volumes separados de música, efeitos e ambiente; criaturas e
  máquinas Égide com posição (atenuação, pan estéreo e som abafado atrás);
  fauna ambiente em todo mundo com biosfera, que se cala na chuva; trovões
  também em chuva comum; neblina e noite mais calmas.

## Pendências já conhecidas
- **Bancadas só na superfície:** o documento prevê bancadas também a bordo,
  mas o interior da nave-mãe ainda não aceita estações (isso é a P6).
- **Recursos exclusivos da v8** (294–299) ainda não têm receitas próprias.
- **Ferramentas** ainda usam os nomes e efeitos antigos (Mark I–VI é a P5).
- **Saves antigos:** quem já estava num mundo hostil sem traje adequado passa
  a sofrer o dano progressivo ao sair da nave.
- **Gases** (O, N), água e fluidos ainda não são coletáveis como elementos.
  O "sifão" do documento é o tier 1.
- **Inventário:** com 41 tipos de elemento, ele enche rápido. Vale avaliar
  na P3 uma mochila de amostras com mais slots, ou empilhar mais que 64.
