# Jardins de terraformação abandonados (worldgen v18)

- Regras do lugar: `src/universe/terragarden.rs`; regras em jogo: `src/game/terragarden.rs`.
- Só universos novos (v18, marcador A382). Fora dos jardins, o terreno é o da v17, que fica congelada em `frozen_terrain.rs`. `AETHER_WORLDGEN=17` cria um universo v17.
- **Onde:** mundos rochosos com pelo menos 8 kPa de ar, entre 210 e 312 K no lugar, em chão plano e seco. São mais comuns onde nada vive. Não ficam a menos de 160 m do ponto de pouso nem por cima de ruínas, cidades, maravilhas, ninhos ou basalto.
- **O que há:** uma praça de 26 m de raio com o núcleo no meio, três torres de ar (uma quebrada), oito canteiros com duas árvores cada, alguns sob estufas de vidro furadas, e um baú.

## Por que pararam

O núcleo é uma estação de restauração (bloco 1176) que já recebeu o que a equipe tinha. O botão direito conta a última anotação e retoma o projeto do ponto em que parou.

| Motivo | O que já está lá | O que falta |
|---|---|---|
| Guerra no Céu | solo pronto, 2 a 5 tipos de semente | os outros tipos |
| Solo doente | os 8 tipos de semente, 1 adubo | 3 adubos |
| Frio (abaixo de 266 K) | 4 adubos, 5 a 7 tipos de semente | 1 célula de radioisótopo e os outros tipos |

- Depois disso valem as regras de `docs/RESTAURACAO.md`: solo, plantas e animais voltam com os anos, estações vizinhas se ajudam, quatro completas formam uma reserva. As máquinas do jardim alcançam o dobro da distância, até 400 m.
- A cada oitavo das plantas, mais um canteiro fica verde. Com todos verdes, o núcleo indica o próximo jardim da rede num raio de 14 km e o marca no mapa, se houver espaço para a marca.

## Sem ninguém

- Nos jardins deixados pela guerra as máquinas ainda funcionam mal: os canteiros secam e voltam, um depois do outro, em ciclos de 130 a 280 anos calculados pela semente. Nos outros nada cresce.
- Os blocos só mudam quando o estado de um canteiro muda, e só os que o próprio jardim pôs ali. O que o jogador construiu ou tirou fica como está. O último estado fica em `Memory.gardens`.
- Na volta de uma viagem, a Vesper conta se os canteiros perto do pouso secaram ou voltaram.

## Interface, saves e rede

- Painel Jardim abandonado, na aba Expedição, a menos de 60 m. Criativo: `/tp jardim`.
- Saves antigos abrem sem mudança: os campos novos têm valor padrão.
- Rede: protocolo `/12`, porque uma versão antiga geraria a v18 de outro jeito.
