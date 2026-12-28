# Reservas naturais

- Regras e datas: `src/reserve.rs`. Em jogo: `src/game/reserve.rs`. Painel e minimapa: `src/rendering/reserve_ui.rs`. A geração de terreno não muda em nenhum universo.
- Bloco: Marco de reserva (1177), na categoria Ciência. Receita: 4 tábuas e 1 lingote de ferro. Até 24 reservas, somando todos os planetas.

## Como usar

- Coloque o marco: o círculo de 100 m em volta vira reserva, com o nome do maior animal que vive ali.
- Botão direito mostra o estado. Agachado, muda o raio: 100, 200 e 400 m. Aumentar recomeça a contagem dos anos, porque entra terra que ainda era caçada. Diminuir a mantém.
- Tirar o marco encerra a reserva.

## O que ela proíbe

Vale para todos, inclusive quem a criou, no modo criativo e pela rede.

- Blocos naturais não quebram. As ferramentas que levam vários blocos deixam os que são da reserva.
- O que foi colocado por jogadores continua podendo ser desmontado, e construir é livre.
- Animais e criaturas pacíficas não são feridos. Quem ataca você pode ser combatido, e uma luta começada pode terminar.
- Só quem criou a reserva, ou quem hospeda o mundo, muda o raio ou tira o marco.

## O que os anos fazem

| Efeito | Quando |
| --- | --- |
| Populações caçadas na região (célula de 2 km) se refazem 3 vezes mais depressa | desde o começo |
| Uma espécie extinta na região volta depois de uns 13 anos, e não de 40 | se a reserva durar |
| Os lugares vazios da fauna vão sendo ocupados | até 20 anos |
| Os animais deixam chegar até 3 vezes mais perto | até 20 anos |

O estado sai da data do marco, então décadas de viagem não custam nada. Quem já vivia ali continua no mesmo lugar: só os lugares vazios mudam. Num teste com 60 mundos, a reserva cheia teve 19% mais animais que a mesma terra sem ela; o jogo limita a 24 os animais em volta do jogador.

Aos 5, 20 e 50 anos a reserva rende 30, 80 e 200 de experiência e entra na crônica. O retorno de uma viagem conta como cada uma está.

## Dados

- `Memory::reserves`, com valor padrão: saves antigos abrem sem reservas.
- Protocolo de rede `/14`: a reserva passa entre jogadores como as estações de restauração. Todos precisam da mesma versão do jogo.

## Limites

- Colher plantas, abrir baús, pescar e escavar terra fofa com o pincel continuam permitidos.
- Árvores que renasceram depois de derrubadas, e a mata plantada por estações, contam como colocadas e podem ser cortadas.
- Erupções, meteoros e pragas não respeitam a reserva.
