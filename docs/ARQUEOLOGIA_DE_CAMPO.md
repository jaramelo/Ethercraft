# Arqueologia de campo

O drone auxiliar lê uma ruína de salas (v9 ou mais nova) através do chão e deixa uma planta de escavação. O pincel faz o resto.

## Mapear

- A até 45 m de uma ruína, **Shift + X** manda o drone. Ele voa sobre ela em faixas de 3 m, de ponta a ponta, e escreve no mapa o que há embaixo de cada faixa: terra fofa, baús e relicários ainda fechados.
- O mapa só tem o que o chão tem naquele momento. O drone lê os blocos de verdade: um achado que já saiu ou um baú já aberto não aparece. Se o chão ainda não carregou, ele espera e pede que você se aproxime.
- **Mk I** lê o térreo. **Mk II ou melhor** lê também o porão, e repassa uma ruína que o Mk I já tinha feito sem repetir pontos. Marks maiores voam mais depressa (6,5 a 11 m/s).
- Mapear gasta o dobro da bateria, e nesse tempo o drone não coleta nem analisa. X, Shift + X, bateria vazia ou se afastar interrompem o voo; as faixas lidas ficam guardadas.

## Escavar

A planta fica na página Expedição: paredes, móveis, salas (o nome aparece com o mouse em cima), sua posição e cada ponto. Os pontos também aparecem no mapa pequeno, e o canto da tela diz a direção, a distância e a profundidade do mais próximo.

| Ponto | Recuperado | Perdido |
| --- | --- | --- |
| Terra fofa | com o pincel | quebrada com picareta |
| Baú, relicário | ao abrir | quebrado fechado |

Um achado tirado com o lugar já no mapa vale 5 de experiência a mais e dá uma segunda leitura de DNA antigo, quando o lugar tem uma espécie perdida.

Quando a planta está inteira e não sobra nada no chão, o sítio fica **documentado**: 20 de experiência, mais 4 por achado recuperado e mais 40 se nenhum se perdeu. Ele entra na crônica e no expositor de achados arqueológicos da Lázaro-09.

## Dados

- `Memory::digs`, com valor padrão: saves antigos abrem sem mapas. São guardados até 64; os documentados mais antigos saem primeiro.
- As regras ficam em `src/fieldwork.rs`, o jogo em `src/game/fieldwork.rs` e o desenho em `src/rendering/fieldwork_ui.rs`.
- O terreno e o protocolo de rede não mudam. `ruins_v9.rs` só ganhou funções de leitura.

## Limites

- Só as ruínas de salas têm terra fofa e planta. Ruínas v7 e v8 e cidades v10 ficam de fora.
- O mapa é de cada jogador. Um achado que um amigo tirar conta como perdido no seu.
