# Colinas de ruínas (worldgen v19)

Uma colina é um lugar bom demais para ficar vazio: de três a cinco povos moraram ali, um depois do outro, e cada um construiu em cima do que o anterior deixou. O alto é a cidade mais nova; o fundo, a primeira.

- Só universos v19 (marcador A383) ou mais novos. Fora das colinas, o terreno é o da v18, que fica congelada em `frozen_terrain.rs`. `AETHER_WORLDGEN=18` cria um universo v18.
- Mundos rochosos, sem oceano exótico por cima, entre 200 K e 340 K, e nem todos têm. `/tp colina` leva à mais próxima.
- `universe/tell.rs` decide lugar, história e blocos a partir do hash do lugar. Nada é gravado para a colina existir.

## Camadas

Cada camada tem 6 blocos de altura: piso, cômodos de 6 × 6 com 4 de altura, e por cima a camada do que acabou com ela. A primeira é sempre d'Os Fundadores e a última d'Os Catadores; entre elas ficam de uma a três destas, nesta ordem: Os Oleiros, A Cidade de Vidro, A Ordem da Pedra, O Abrigo.

| Fim | O que ficou por cima | Cômodos soterrados |
|---|---|---|
| Incêndio | pedregulho e carvão | 45% |
| Enchente (só com mar de água) | sedimento | 55% |
| Terremoto | pedregulho | 65% |
| Guerra (sempre no Abrigo) | rocha vulcânica, pedregulho, aço | 45% |
| Fome | terra | 25% |
| Partida | terra e pedregulho | 10% |

## Explorar

1. Leia a **Placa de época** (bloco 1178) com o botão direito: quem morou, de quando a quando, como viviam e por que acabou. A Vesper aponta a descida.
2. A descida é um retângulo de pedregulho no piso. Cave: há uma escada embaixo.
3. Cada camada tem um baú ao lado da placa; na mais funda o baú é de relíquia. Há terra suspeita em alguns pisos, para o pincel.
4. A sonda de testemunhos, usada na colina, diz a que profundidade estão os pisos.

A ficha de campo mostra a linha do tempo lida até agora. Cada placa vale 30 XP e a história inteira, 150. Fora do lugar de origem, a placa não conta nada.

## Décadas depois

Com todas as placas lidas, a história é enviada por rádio. Quem ouve leva tempo para chegar:

- 25 anos: um cômodo do alto é consertado, com luz, baú e uma placa que diz quem o fundou.
- 60 anos: são três cômodos.

O posto só ocupa blocos que ainda estão como o gerador (ou o próprio posto) deixou: o que um jogador construiu ou cavou ali fica. Quem não lê todas as placas não recebe ninguém.

## Saves e rede

- `Memory::annals` guarda, por colina, as placas lidas, o ano do envio e o estágio do posto. Saves antigos abrem sem o campo.
- Rede: protocolo `/15`, porque uma versão antiga geraria a v19 de outro jeito. Em grupo, quem constrói o posto é o líder, pelas placas que o líder leu.
