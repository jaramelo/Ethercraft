# Correções de gráficos e streaming

## Causa observada da parede

Capturas reais com seed `12345` reproduziram a tela cercada por faces cinza.
`dock_mothership` subtraía a meia-largura ao posicionar uma grade cujas células
já vão de `-half_sizes` a `+half_sizes`. Isso colocava o jogador e a câmera
dentro do casco fechado. `hull_center` também somava meias-extensões incorretas.
O casco agora fica atrás do spawn, fora das câmeras, mantendo alcance de embarque.
Não foi necessário aumentar novamente o far plane.

## Outras correções

- Origem dos voxels coarse multiplicada pelo stride; normais no referencial radial.
- Consulta a chunks vizinhos no LOD; fallback procedural nas bordas próximas ausentes.
- Cobertura macro em quatro quadrantes; removidos rebaixamentos artificiais de
  cavernas e saias verticais de até 240 m. Superfícies carregadas têm prioridade.
- Transições suaves de relevo, ruído com faixa correta e um cruzamento radial externo.
- Buffers GPU por chunk e invalidação de vizinhos ao receber, remover ou editar.
- Fila de geração de 32 trabalhos e incorporação de até oito resultados por quadro.
- Terreno distante texturizado; mipmaps em luz linear, filtragem trilinear e anisotropia.
- Uniforms e reconstrução de raios das nuvens corrigidos; iluminação ambiente hemisférica.
- Busca de chão abaixo dos pés; removido congelamento de queda por chunk ausente.
- Crosta de dez metros relativa à superfície real, impedindo cavernas de romper
  acidentalmente toda a superfície em regiões abaixo do raio médio.

## Segunda rodada

- **Streaming em casca de superfície:** o cubo 11×11×11 virou uma faixa ao longo
  do relevo: 3×3×3 ao redor do jogador (cavernas e escavação) mais todo chunk a
  até 60 m da superfície local, num alcance horizontal de 2× o raio do menu
  (padrão 10 chunks = 320 m, antes 160 m). O número de chunks é parecido
  (~1 200–1 600), mas eles não são mais gastos com céu vazio ou rocha maciça.
- **Nuvens volumétricas:** camada a 700 m acima do raio médio, com 320 m de
  espessura, em ray‑march com fBm de 5 oitavas e sombra em direção ao sol
  (Beer–Lambert). A cobertura segue o clima e a pressão atmosférica.
- **Variação por bloco:** o shader reconstrói a célula global do voxel e aplica
  tonalidade de ±7% e rotação/espelhamento da textura (`textureSampleGrad`, sem
  costuras de mipmap), sem quebrar o greedy meshing.
- **Terreno distante:** normais suaves por vértice, sem facetas low‑poly, e o
  material amostrado na superfície real (antes, 5 m acima do raio médio, o que
  pintava biomas errados).
- **Câmera em 3ª pessoa:** colisão com voxels, aproximando‑se do jogador quando
  há terreno no caminho.
- **Morte/respawn:** com HP 0 o astronauta volta ao ponto de pouso com sinais
  vitais cheios. Saves gravados com HP 0 carregam com HP 100.
- **Diagnóstico:** `AETHER_DEBUG_HIDE=far,terrain,hull,actors,particles` oculta
  camadas de renderização. Com ele confirmei que os "triângulos escuros" nos cantos da
  3ª pessoa são degraus reais de 1 bloco (faces laterais com AO), não um erro de malha.

## Validação e limites

Testes unitários cobrem escala/extensão coarse, normais radiais, cobertura macro,
ausência de saias, transições de relevo, invalidação de malhas, redução do raio,
chão sob um teto, mipmaps e spawn externo ao casco.

Capturas em primeira e terceira pessoa foram inspecionadas usando seed `12345`,
primeiro com diretório limpo e depois com uma cópia dos saves existentes.
Os saves originais não foram alterados pelos testes gráficos.

Na execução final com geração limpa, dez segundos de caminhada em primeira
pessoa terminaram com 1 331 chunks carregados, HP 100 e altitude de 1 m, sem
retorno involuntário à superfície ou queda na caverna que ocorria antes da
correção da crosta. Captura local: `target/graphics-verified.png`.
Validações finais: 92 testes aprovados, Clippy com `-D warnings` e build release.

Ainda não há equivalência visual com Minecraft: as malhas de atores/casco são
simples, a colisão do personagem é incompleta, as transições de LOD podem aparecer,
e as nuvens são um efeito procedural, não uma simulação volumétrica planetária completa.
Não foram medidos FPS ou tempos percentis de frame em diferentes GPUs.

O relevo procedural mudou. Saves não foram migrados nem apagados; deltas antigos
podem ficar deslocados em relação ao relevo novo. Para comparar geração limpa:

```powershell
cargo build --release
.\target\release\aether_engine.exe 12345 --play --save-dir .\saves-graphics-comparison
```

## Medição de GPU (27/12/2026)

- `AETHER_FRAME_LOG` agora imprime o tempo de GPU por etapa (`src/rendering/gpu_timer.rs`).
- Meça sempre com `AETHER_UNCAPPED=1`: a 60 FPS a RX 580 baixa o clock e esconde diferenças.
- Céu e nuvens depois do terreno: quadro 11,3 → 7,6 ms, duas rodadas de cada, planeta classe 1, 1280×720.
- HDR + ACES + halo: cerca de 0,45 ms por quadro.
- Corte por oclusão (conectividade de cavernas): testado e retirado. Na superfície, 7,62/7,65 ms com e 7,61/7,69 sem.
- Oclusão dentro de cavernas não foi medida.
