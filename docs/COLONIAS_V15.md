# Animais arquitetos (worldgen v15)

- Dados e forma: `src/universe/builders.rs`; regras em jogo: `src/game/builders.rs`.
- Só universos novos (v15, marcador A37F). O terreno é o da v14 mais os ninhos; a v14 fica congelada em `frozen_terrain.rs`. `AETHER_WORLDGEN=14` cria um universo v14.
- Uma célula de 1 km guarda no máximo um ninho, em mundo vivo, chão seco, desnível de até 6 m e clima médio de 272 a 325 K, longe de ruínas, cidades, maravilhas, árvores-mundo e do ponto de pouso.
- **Catedral de cupins:** torre de 24 a 44 m, chaminé, berçário, rampa em volta, jardim de fungos 13 m abaixo e câmara da rainha. Mais comum em terra seca.
- **Cidade subterrânea de roedores:** salão, despensas e de 2 a 5 galerias com saída própria.
- Vida da colônia: ciclos de 160 a 400 anos, 78% deles habitados. Uma obra nova a cada 18 anos de trabalho, até 9 torres ou 5 galerias. Tudo sai do hash e do ano.
- O gerador entrega o ninho do ano 0. As obras dos anos seguintes entram como edições do mundo, quando o jogador chega perto.
- Consertos: um bloco a cada 2,5 s. O que o jogador colocou não é tocado.
- `ecomemory`: cada morador morto tira 4% da colônia; extinta, só volta depois de 40 anos.
