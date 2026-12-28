# Rede de restauração ambiental

- Regras e datas: `src/restoration.rs`. Em jogo: `src/game/restoration.rs`. Painel e minimapa: `src/rendering/restoration_ui.rs`. A geração de terreno não muda em nenhum universo.
- Bloco: Estação de restauração (1176), na categoria Ciência. Receita: 2 lingotes de ferro, 1 de cobre, 2 vidros e 2 tábuas. Até 48 estações por jogador, somando todos os planetas.

## Como usar

- Coloque no chão, a céu aberto. Botão direito com o item na mão entrega; com a mão vazia, mostra o estado.
- Pede 4 adubos (o solo) e 8 tipos diferentes de semente ou muda (as plantas). Tipo repetido não é gasto. A última muda especial entregue vira uma em cada três árvores, se a linhagem vive no planeta.
- Onde a média é de 205 a 266 K o solo vive congelado: a estação pede também uma célula de radioisótopo, que dura enquanto a estação existir.
- Não serve com menos de 8 kPa de ar, acima de 316 K, abaixo de 205 K, debaixo da terra ou longe do chão.

## O que acontece com o tempo

Cada estação é uma anotação com data. O estado em qualquer momento sai dela, então décadas de viagem não custam nada e olhar mais vezes não muda o resultado.

| Fase | Tempo no melhor clima | O que muda no mundo |
| --- | --- | --- |
| Solo | 15 minutos | gramado em blocos até 24 m; o piso colocado pelo jogador fica |
| Plantas | 12 anos | plantas no chão e 10 árvores; a área cuidada vai de 40 a 200 m |
| Animais | 16 anos, a partir de metade das plantas | espécies extintas pela caça na mesma região de 2 km voltam |

- O clima vale de 40% a 100% da velocidade. Mundos sem vida ficam em no máximo 50% e não recebem animais.
- Sem visita, uma espécie extinta leva 40 anos para voltar. Com a estação completa, volta na data em que ela se completou, ou 5 anos depois da extinção.
- Dentro da área cuidada, as clareiras da sucessão ecológica (v14 em diante) ficam até 40 anos adiantadas. Isso vale para as plantas, os animais e as leituras.

## Rede

- Estações a menos de 600 m se ligam. Cada vizinha dá 25% de velocidade, até o dobro com quatro.
- Duas ligadas com metade das plantas formam um corredor de 60 m para cada lado.
- Quatro ou mais ligadas, todas completas, formam uma reserva natural: 250 XP e uma linha na crônica.

## Compatibilidade

- Saves antigos abrem sem estações. Retirar uma estação encerra o cuidado; o gramado e as árvores ficam.
- Protocolo de rede `/10`: as estações são compartilhadas, e todos precisam da mesma versão.
- Para testar no criativo: entregue os itens e use `/anos 30`.
