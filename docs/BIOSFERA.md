# Biosfera e arquitetura voxel: auditoria das 200 teses (02/01/2027)

Base: `JarameloCraft_Aether_Biosfera_Arquitetura_Voxel_80k_Palavras.md`.
O próprio documento diz que nem tudo deve entrar: só o que melhora o jogo de forma medida.
Avaliação feita lendo o código, com testes e capturas. **Não é avaliação de quem jogou.**

## Feito nesta rodada

### Sentidos (161 a 164, 167)
- Parede e morro tapam a visão de inimigos e animais. Vidro não tapa a dos animais.
- O inimigo procura por 6 s no último lugar onde notou você.
- Ele ouve passos, corrida, ferramenta e tiro; rocha corta o alcance pela metade.
- Animal percebe menos quem chega por trás. O faro continua valendo.

### Leviatãs (115, 116)
- Os grandes caçadores do mar fugiam do jogador. Agora lutam.
- Ciclo: cerca, avisa (brilha e ruge), investe em linha reta, cansa.
- Cansado, leva o dobro de dano. Muito ferido, vai embora.
- Atrás de rocha por 6 s, ele perde você. O rugido espanta os outros animais.

### Desabamento (101, 102, 106, 108, 109)
- Tirar o apoio de uma construção faz a parte solta cair inteira.
- Nada some nem duplica: os blocos mudam de lugar. Vidro que cai 3 m vira item.
- Fere quem está embaixo.
- **Não caem:** terreno, árvores, ruínas, o que já flutuava, e partes com baú, máquina ou aparelho.
- No criativo não há desabamento.

### Cidades enterradas, terreno v22 (131 a 150)
- `universe/wfc.rs`: módulos com encaixes, giros sem repetição, menor entropia, volta atrás.
- `universe/warren.rs`: dois andares sob um quiosque, com escada em espiral.
- O caminho até o cofre é traçado antes; o resto é preenchido em volta.
- O que não dá para alcançar a pé volta a ser rocha.
- Testado: 120 cidades, todas com caminho até o cofre e todos os baús, sem cair.
- Máquinas de guarda nos salões. Criativo: `/tp enterrada`.
- **Só em universos novos.** Os antigos não mudam.

### Também
- Marcadores com categoria e cor (aba Expedição, mapa e bússola).
- Base: o raio ao lado do aparelho dá energia a ele primeiro.
- Corrigido: após pousar no mar, quem morria voltava no leito. Agora volta na superfície.
- Base: máquinas trabalham até 40% mais rápido com amostras já estudadas.

## As 200 teses

| Teses | Estado | Onde ou por quê |
|---|---|---|
| 1 a 10 fundamentos | Regra seguida | uma fonte de verdade, sementes, versões de terreno |
| 11 a 20 espaço e chunks | Já existia | `voxel/cubesphere.rs`, `streamer.rs`, testes de costura |
| 21, 23, 24 malha por bits | Não feita | a malha atual já funde faces; troca só com ganho medido |
| 22, 25 a 30 malha | Já existia | `voxel/mesher.rs`, luz e oclusão por voxel |
| 31 a 33, 36, 37 SVO, SVDAG, NanoVDB | Fora | guardam repetição; aqui cada bloco tem dados e muda |
| 34, 38 a 40 níveis e horizonte | Já existia | `voxel/horizon.rs`, `lod.rs` |
| 35, 64, 65 Cone Tracing | Fora | muita memória e luz vazando em parede de 1 bloco |
| 41, 42, 46, 47 arena de GPU | Já existia | `rendering/mesh_arena.rs` |
| 43, 44, 50 desenho indireto, descarte na GPU | Fora | medido em terreno aberto: a GPU usa 3,4 ms de 16,7 ms por quadro; o terreno opaco, 1,6 ms |
| 45, 48, 49 visibilidade, instâncias, níveis | Parcial | descarte por câmera na CPU; níveis por distância |
| 51 a 60 WGPU e WGSL | Já existia | um passo de compute, testes de shader |
| 61 a 63, 66 a 69 luz | Já existia | `voxel/light.rs`, sol e estrelas por temperatura |
| 70 a 80 atmosfera, clima, imagem | Já existia | raios, nuvens com sombra, vento, chuva, ACES |
| 81 a 84 água | Já existia | `simulation/water.rs`, `universe/liquid.rs` |
| 85, 90 gases e fogo como campo | Feita | `game/gas.rs`, `game/fire.rs`; ver `docs/FISICA_E_COLOSSOS.md` |
| 86, 87 Lattice Boltzmann | Fora | laboratório; não muda nada que se jogue |
| 88, 89 ondas e cáusticas | Já existia | `voxel_textured.wgsl` |
| 91 a 93, 98, 100 partículas | Já existia | `rendering/gpu_particles.rs` |
| 94 a 97, 99 colisão e assentamento | Feita | `game/blast.rs`: escombros voam, pousam e voltam a ser bloco |
| 101, 102, 106, 108, 109 desabamento | Feita | `game/collapse.rs` |
| 103 a 105, 107 corpo rígido, tensão | Parcial | a parte cai reta e animada; não gira nem quebra por peso |
| 110 inspeção de partes soltas | Não feita | |
| 111 a 130 colossos | Feita | `simulation/colossus.rs`: 5 corpos de blocos, de 60 a 10.000 m; andar em cima, minerar, derrubar |
| 131 a 150 WFC | Feita | `universe/wfc.rs`, `warren.rs`; um só estilo de cidade |
| 151 a 160 microfauna | Já existia | bandos, borboletas, vaga-lumes, folhas |
| 161 a 164, 167 sentidos | Feita | `simulation/enemies.rs`, `biosphere.rs` |
| 165, 166, 168, 169 manada, caça, migração | Já existia | `simulation/hunt.rs`, `universe/foodweb.rs`; sem papéis na alcateia |
| 170 registro das decisões | Não feita | |
| 171 a 180 animação | Parcial | corpo e patas seguem o chão; sem apoio por pata nem ferramenta de autoria |
| 181 a 190 mods | Não feita | abriria código de terceiros no jogo; pede decisão à parte |
| 191 a 196, 198 a 200 medição e testes | Parcial | há bateria, terrenos congelados e medição de quadro |
| 197 duas máquinas reais | Não feita | precisa de duas máquinas |

## Limites conhecidos
- No multiplayer, a luta do leviatã roda na máquina de quem cuida da área.
- A parte que cai desce animada, com poeira e som; não gira no ar.
- Construções com mais de 1500 blocos contam como firmes.
- Dificuldade do leviatã e dos guardas não foi equilibrada jogando.
