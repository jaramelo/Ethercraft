# Atlas vivo e bússola biológica

Regras em `src/game/atlas.rs`; painel e mapa em `src/rendering/atlas_ui.rs`.

## Atlas

- Anota sozinho, a pé, os lugares alcançados: cavernas com vida, colônias construtoras, montanhas ressonantes, jardins abandonados, clareiras, instalações, maravilhas, fontes e passagens de manadas. Cada página nova vale 5 XP.
- Guarda como o lugar estava na última visita e em que ano. A **estimativa de hoje** sai das mesmas regras que movem cada sistema, então é o que se encontra ao chegar. Ela não sabe do que outros jogadores fizeram sem que o jogo tenha recebido.
- Voltar a um lugar que mudou depois de um ano ou mais confirma a mudança: 20 XP e uma linha na crônica. O retorno de uma viagem também diz quantos lugares conhecidos mudaram.
- Página Expedição, painel Atlas vivo: mapa do relevo de 1,2 a 80 km de largura, filtro por tipo, lista por distância e o botão Marcar, que põe um marcador na bússola. Um anel dourado mostra o que deve ter mudado. Os lugares também aparecem no mapa pequeno.
- Até 400 lugares por universo; depois disso sai a página lida há mais tempo.

## Bússola biológica (item 984)

- Feita com 1 bobina de cobre, 3 fibras vegetais e 1 vidro. Na mão, aponta para a fonte mais próxima de um cheiro. O botão direito troca o que ela procura:

| Cheiro | Alcance |
|---|---|
| Colônias com moradores | 1,8 km |
| Animais, também debaixo da terra | 120 m |
| Gigantes | 4 km |
| Plantas doentes | 1,2 km |

- Chuva e tempestade elétrica reduzem o alcance à metade.

## Saves e rede

- O atlas fica em `Memory.atlas`, com valor padrão: saves antigos abrem com ele vazio. É de cada jogador e não passa pela rede; protocolo e terreno não mudam.
