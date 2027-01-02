# HUD de gameplay (01/01/2027)

Base: a imagem "HUD Sci-Fi em Mundos Voxel". Todo número vem do jogo.

## Telas (`rendering/gameplay_hud.rs`)
- **A pé:** ambiente à esquerda, objetivo à direita, vitais, barra rápida e radar.
- **Mergulho:** profundidade e pressão no lugar do clima; mira circular.
- **Voo:** velocidade, altitude, V/S, traje e piloto; radar verde no centro.
- **Mapa (N):** abas, mapa do sistema e ficha de destino; a HUD some.
- Alvo de pouso ou marcador aparece sobre o mundo, com a distância.
- Ícones são desenhados em vetor; não há arquivo novo de arte.

## Gameplay (`game/field_senses.rs`)
- **Pressão por profundidade:** um nível a cada 50 m de mar, até o nível 5.
- Traje Mark N mergulha até o nível N; a Fita vedante soma um.
- **Detector de movimento:** hostis a até 45 m; na água, também nadadores grandes.
- **Aviso de tempestade:** até 2 minutos antes, com contagem.
- **Pouso assistido:** botão no voo; usa o marcador, se houver.

## Diferenças da imagem
- A SSTO não tem combustível nem integridade no jogo; o painel mostra o traje.
- Na descida automática a velocidade não é exibida: o voo salta no tempo.

Captura: `AETHER_UI_SHOT=hud|alerta|mergulho|nav|creditos`.

- **Direita e esquerda:** a tela mostra o mundo espelhado; mapa e bússola seguem a tela.
