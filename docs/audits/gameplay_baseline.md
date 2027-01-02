# Linha de base e resultado

Antes: `main` em 5597940. Depois: branch `teses-95`.

## O que estava quebrado antes

| Ponto | Antes | Depois |
|---|---|---|
| Sair da água em piscina funda | 12 de 12 casos presos | 12 de 12 saem |
| Bússola e mapas | direita e esquerda trocadas em 16 de 16 direções | mesma mão da tela |
| Norte perto do polo | salto de 180° | contínuo |
| Vista ao cruzar certas regiões do planeta | virava até 125° sozinha | fica onde o jogador deixou |
| Receitas da Refinaria | 0 | toda bancada faz algo |
| Cores de tinta possíveis | 8 de 16 | 16 de 16 |
| Décimo marcador | apagava um antigo | é recusado com aviso |
| Gigante do mar | feria sem aviso | avisa, investe e desiste |
| Chão acima de 120 m | sumia | desenhado até 3 km |
| Fila de terreno em órbita | continuava crescendo | cancelada |
| Divisas entre regiões do planeta | 2146 pontos sem chão em 12 divisas (mundo de 600 km) | 0 |

## Medidas no Windows 11, RTX 3070

**Chão distante faltando em voo a 300 m/s** (peças, mediana e pior caso em duas rodadas):

| Altura | Versão intermediária | `67221f8` |
|---|---|---|
| 150 m | 117 (135) e 121 (151) | 0 (8) e 4 (12) |
| 1200 m | 1 (104) e 8 (101) | 1 (5) e 1 (8) |

Quadro nesse voo: p50 1,8 a 1,9 ms; p95 3,0 a 3,6; p99 7,1 a 8,3; pior 27 ms. Memória do chão distante: até 155 dos 160 MB.

**A pé, no mesmo ponto, 30 s sem limite de quadros** (p50 / p95 / p99 em ms):

| Planeta | `main` | `a737c63` |
|---|---|---|
| classe 1, rodada 1 | 3,56 / 4,25 / 4,68 | 3,58 / 4,28 / 4,63 |
| classe 1, rodada 2 | 3,59 / 4,20 / 4,33 | 3,57 / 4,03 / 4,50 |
| classe 9, rodada 1 | 2,69 / 4,40 / 5,33 | 2,76 / 4,45 / 7,10 |
| classe 9, rodada 2 | 2,71 / 4,41 / 5,00 | 2,74 / 5,24 / 5,74 |
| classe 21, rodada 1 | 8,98 / 10,13 / 11,01 | 9,14 / 10,35 / 13,10 |
| classe 21, rodada 2 | 9,50 / 18,93 / 24,96 | 9,19 / 10,16 / 11,39 |

As duas versões são praticamente iguais. A rodada 2 do `main` na classe 21 foi feita em outro dia e destoa da primeira.

**Partida automática de 10 minutos** (`a80a42b` com três correções que depois entraram aqui de outra forma): sem travar, 60 quadros por segundo com limite, 5 engasgos de 50 a 220 ms, memória de 1035 para 1124 MB enquanto o terreno carregado crescia. O robô andou 119 m e parou com a mochila cheia, então ela não avalia a progressão.

## O que não foi medido

- Uma pessoa jogando a primeira sessão.
- Duas máquinas em duas redes reais, com o Radmin VPN.
- A máquina mínima de `BENCHMARK_V10.md` (i5-4590 com RX 580).
- Windows 10.

## Sessão longa na nuvem (01/01/2027, commit 6930dbc)

Quatro janelas ao mesmo tempo, sem placa de vídeo, 1 a 2 quadros por segundo. Memória do processo em MB:

| Partida | Duração | 10 min | 30 min | Fim |
|---|---|---|---|---|
| Voando | 60 min | 1133 | 1211 | 1190 |
| Presa numa cova | 60 min | 1072 | 1241 | 1306 |
| A pé, semente 777 | 50 min | 1130 | 1196 | 1261 |
| A pé, semente 2026 | 50 min | 1121 | 1203 | 1261 |

Nenhuma queda. A memória sobe em degraus, com trechos longos parados; recolher a memória livre devolveu de 36 a 110 MB. A simulação sem janela, com o robô, jogou 4 horas de jogo (semente 777) e foi de 38 a 177 MB, também em degraus.

**Limite:** com tão poucos quadros, um vazamento pequeno por quadro não apareceria. FPS, engasgos e memória da placa em sessão longa continuam sem medir num PC de verdade.
