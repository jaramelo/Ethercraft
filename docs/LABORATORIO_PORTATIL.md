# Laboratório portátil

O **Laboratório portátil** (item 986; 1 sensor espectral, 1 placa de circuito, 2 vidros e 1 lingote de ferro) analisa, com o botão direito, o que está na mira a até 5 m. A análise leva 2,5 s e gasta 2 de bateria do traje. Guardar o aparelho antes do fim perde a amostra.

## O que ele lê

Nada é sorteado para o texto: cada número vem do sistema que já governa aquilo no jogo.

| Matéria | O que mostra | De onde vem |
| --- | --- | --- |
| Rocha | elemento principal fora o oxigênio, profundidade, dureza, composição | `geochemistry::assay_host` |
| Planta | espécie, quantos pés em 15 m, doença, estágio da terra | `cover_species`, `food_plants`, `arbor_life`, `succession`, `plague` |
| Inseto | linhagem, flores em 25 m, doença das flores | `flutter` |
| Tecido animal | família, clima em que vive, população que a caça deixou, espécies no lugar | `species`, `ecomemory`, `foodweb` |
| Líquido | qual é, perigo, elementos solúveis no leito, esporos, cinza | `liquid`, `geochemistry` |
| Ar (mire o céu aberto) | pressão na altitude, oxigênio, esporos, cinza | `Planet::air_at`, `plague` |

A temperatura anotada é a do clima do lugar, sem a hora e o tempo do dia, para que duas leituras possam ser comparadas.

A amostra não mata nem arranca nada. O bicho se assusta e vai embora. Uma folha doente conta como amostra da praga, e uma folha de cultivo fugido conta para o estudo dele.

## O que cada leitura ensina

Vale no mundo inteiro onde a leitura foi feita, enquanto o dossiê existir.

- **Rocha:** a mesma família de rocha solta 1 elemento a mais em 1 de cada 3 blocos.
- **Planta:** a mesma espécie rende 1 a mais em 1 de cada 3 colheitas. Uma árvore com linhagem dá o dobro de frutos quando está carregada.
- **Inseto:** as colmeias enchem 25% mais rápido.
- **Tecido:** a espécie só percebe o jogador a uma distância 1,5 vez menor. Num ser exótico, os golpes causam 20% mais dano.
- **Líquido:** depois de analisar água, a eletrólise gasta metade da bateria.
- **Ar:** o traje gasta 15% menos oxigênio.

## Dossiês

Leituras a menos de 400 m umas das outras formam um dossiê. Num mundo vivo ele fica completo com as seis matérias; num mundo morto, com rocha e ar. Cabem 48 dossiês de até 24 leituras.

Cinco anos ou mais depois, repetir a mesma amostra no mesmo lugar compara as duas leituras: a praga que chegou, a mata que virou campo, a população que se recuperou. Uma mudança rende XP e entra na crônica. Se nada mudou, o aparelho diz isso. Na volta de uma viagem, a Vesper lembra o dossiê antigo mais próximo.

A página EXPEDIÇÃO lista os dossiês, com a primeira e a última leitura, e o mapa pequeno marca cada um com um quadrado. Shift+clique em **Apagar** joga fora o dossiê e o que ele ensinou.

## Compatibilidade

- Terreno, geração e versão de rede não mudaram. Os dossiês são de cada jogador.
- `Memory::dossiers` é um campo novo com valor padrão: saves antigos abrem sem dossiês.
- Em universos anteriores à v14 não há leitura de população nem de praga; o resto funciona.

## Código

`src/fieldlab.rs` (regras), `src/game/fieldlab.rs` (jogo), `src/rendering/fieldlab_ui.rs` (telas).
