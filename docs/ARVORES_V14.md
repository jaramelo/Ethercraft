# As 72 linhagens de árvores (worldgen v14)

- Dados: `src/universe/arbor.rs`, 12 arquiteturas × 6 linhagens; o id é a ordem da tabela.
- Só universos novos (v14). As versões 0 a 13 geram o mesmo terreno, conferido por `frozen_terrain.rs`.
- Cada linhagem declara altura, copa, tronco, cores, brilho, temperatura, gravidade máxima e umidade.
- Cada planeta usa até 8 linhagens por clima; manchas de ~150 m formam bosques.
- Cerca de metade das matas continua com a flora antiga, além das cerejeiras e dos bosques luminosos.
- O nome do bosque atual aparece no "Guia de espécies locais".
- Fotografar: `AETHER_WORLDGEN_SCENE=arbor`, com `AETHER_ARBOR=<id>` opcional.
- Pressão: usa a faixa da espécie de flora do bioma, sem faixa própria.
- Ainda sem: radiação, época de floração, frutos, seiva e madeira próprias.
- Mudas plantadas pelo jogador ainda viram a árvore comum.
