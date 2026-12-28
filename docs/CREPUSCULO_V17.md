# Planetas de crepúsculo eterno (worldgen v17)

- Regras do planeta: `src/universe/twilight.rs`; regras em jogo: `src/game/twilight.rs`.
- Só universos novos (v17, marcador A381). O terreno dos outros planetas é o da v16, que fica congelada em `frozen_terrain.rs`. `AETHER_WORLDGEN=16` cria um universo v16.
- Todo planeta da classe 22, "Mundo de Crepúsculo Eterno", fica preso à estrela pela maré. Até a v16 essa classe só tinha o nome: o Sol nascia e se punha. Luas sorteadas nessa classe viram a classe 33, porque uma lua fica presa ao planeta, não à estrela.
- **Sol:** direção fixa, tirada da semente. No meio da faixa ele fica 3° acima do horizonte. Um balanço de 2° por "dia" faz o Sol subir e descer um pouco. O ponto de pouso padrão (+X) fica na faixa.
- **Temperatura:** depende só da altura do Sol, com uma variação regional de até 8 K. Vai de cerca de 117 °C sob a estrela a -96 °C no lado oposto, ao nível do mar. A órbita desloca a média da faixa em até 9 K.

| Zona | Ar | O que há |
|---|---|---|
| Lado da noite | abaixo de -21 °C | mar congelado, neve, noite permanente |
| Borda fria | -21 a -1 °C | gelo quebrado em placas, mata boreal |
| Faixa de crepúsculo | -1 a 31 °C | florestas, rios e mar aberto |
| Borda quente | 31 a 49 °C | savana, leitos de rio secos |
| Lado do dia | acima de 49 °C | vidro, obsidiana e planícies de sal |

- **Mares:** o nível é o mesmo no planeta todo. No lado da noite a água tem de 1 a 14 m de gelo por cima e continua líquida embaixo. No lado do dia o fundo dos mares subiu acima desse nível, sem degrau, e virou halita e gipsita.
- **Tempo:** chuva, névoa e raios na faixa; poeira no lado do dia; nevasca no da noite. Junto ao chão, o vento frio sopra sempre na direção do Sol.
- **Vida:** plantas e animais seguem a temperatura do lugar, não a média do planeta.
- **Traje:** nesses mundos os níveis de calor e frio são os do lugar em que o jogador está.
- **Descanso:** cama e saco de dormir funcionam na metade do dia em que o Sol está mais baixo. `/time` muda só esse balanço.
- **Guia:** o painel Crepúsculo eterno, na aba Expedição, diz a zona, a altura do Sol e a distância até a faixa. A Vesper avisa a cada travessia; chegar pela primeira vez a cada um dos lados extremos vale 40 XP.
- Criativo: `/tp crepusculo`, `/tp dia` e `/tp noite`.
- Rede: protocolo `/9`, porque uma versão antiga geraria o terreno v17 de outro jeito. Saves antigos abrem sem mudança.
