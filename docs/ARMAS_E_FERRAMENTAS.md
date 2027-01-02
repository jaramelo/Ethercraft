# Armas, ferramentas e animações

## Controles com arma de tiro na mão
- Botão esquerdo atira; segurar repete o tiro.
- Botão direito mira e aproxima a visão; baús e portas continuam abrindo com ele.
- R recarrega; ao esvaziar, a arma recarrega sozinha.
- Arco: segure o esquerdo para puxar e solte para atirar.

## Onde fica cada coisa
| Arquivo | O que tem |
| --- | --- |
| `src/handling.rs` | família de cada item; pente, recarga, coice, mira e projétil de cada arma; mordida das ferramentas |
| `src/game/hands.rs` | mira, coice, recarga, golpes, projéteis em voo, marcas de tiro e queda dos mortos |
| `src/rendering/hand_art.rs` | modelos, golpes e mãos em primeira pessoa; projéteis e riscos de luz |
| `src/rendering/scene.rs` | braços em terceira pessoa; inclinação e queda dos inimigos |

## Regras
- A munição sai da mochila a cada tiro. O pente só conta tiros e não é salvo: nada se perde.
- Flecha, virote, arpão, rede, espuma, isca, plasma e granada voam; balas e raios acertam na hora.
- A flecha e a granada caem com a gravidade do planeta.
- O lança-chamas acende o que queima; criogênico e espumas apagam.
- O canhão de mineração abre 3×3×2 e respeita reservas, baús e estações.

## Ferramentas
| Ferramenta | Blocos por vez |
| --- | --- |
| Broca manual | furo de 2 |
| Broca de impacto e térmica | furo de 3; a térmica corta gelo em um terço do tempo |
| Broca diamantada | furo de 4 |
| Marreta geológica e martelo pneumático | face 3×3 |
| Serras | a árvore inteira |

- Agachado, qualquer ferramenta tira um bloco só.
- Os blocos extras não podem ser muito mais duros que o primeiro, e cada um gasta durabilidade.

## Captura
`AETHER_CHAT="hold <nome>;press fire|aim|reload|strike|none"` com `AETHER_UI_SHOT=hud`.
