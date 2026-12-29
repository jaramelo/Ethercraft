# Basalto ressonante (worldgen v16)

- Dados e forma: `src/universe/resonance.rs`; regras em jogo: `src/game/resonance.rs`.
- Só universos novos (v16, marcador A380). O terreno é o da v15 mais o basalto; a v15 fica congelada em `frozen_terrain.rs`. `AETHER_WORLDGEN=15` cria um universo v15.
- Regiões de basalto existem em mundos com solo de rocha, raio acima de 200 km e pressão acima de 1000 Pa. Cobriram 19% do mundo medido no teste.
- Uma célula de 420 m guarda no máximo uma formação, em chão seco, desnível de até 7 m, longe de ruínas, cidades, maravilhas, árvores-mundo, ninhos e do ponto de pouso.
- **Campo de colunas:** maciço, de 10 a 22 m de raio.
- **Montanha oca:** 27 a 36 m de raio e 34 a 54 m de altura; portão no lado mais baixo, salão, tubo de 2,2 a 6 m no topo e câmara selada 13 m abaixo do salão.
- Árvores, arbustos e mato não nascem na rocha nem no portão, que é marcado por luz natural.
- Nota do tubo: aberto, `c / (2 (L + 1,2 r))`; entupido, `c / (4 (L - 1 + 0,6 r))`, com `r` de 1,5 m e a velocidade do som `c = √(γRT/M)` do ar local (ar respirável ou gás carbônico). As notas medidas vão de 5,4 a 43,3 Hz; os harmônicos as tornam audíveis.
- Diapasão (977): 5 a 80 Hz em semitons. Longe da nota, diz se ela é mais grave ou mais aguda; a menos de 8 Hz, conta os batimentos por segundo; a até 0,55 semitom, a rocha ressoa.
- Na ressonância: o selo cai (só a rocha original; o que o jogador pôs ali fica), o minério mais próximo em 60 m é marcado, a câmara conta uma vez para XP e crônica, e as criaturas próximas ouvem.
- Poeira: ciclos de 110 a 280 anos, 35% deles com o tubo entupido. O gerador entrega o ano 0; as mudanças seguintes entram como edições do mundo quando o jogador chega perto. Entre duas mudanças, o que o jogador fez no tubo fica.
- `ecomemory::Memory::organs` guarda câmaras abertas e o ano da poeira.
- Rede: protocolo `/6`, porque uma versão antiga geraria o terreno v16 de outro jeito. Quem visita também pode abrir câmaras; só quem conduz a área muda a poeira.
