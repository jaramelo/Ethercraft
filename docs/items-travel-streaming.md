# Itens, modo criativo, viagens e streaming sem travamentos

## Streaming

Nada pesado roda mais na thread de desenho:

| Etapa | Onde roda |
| --- | --- |
| Planejar quais chunks carregar (amostras do relevo) | thread `chunk-planner`; só o pedido mais recente é processado |
| Gerar voxels + aplicar edições salvas (disco) | workers `voxel-generator-*` |
| Greedy meshing, AO, terreno distante | workers `terrain-mesh-*` (snapshots `Arc` copy-on-write; editar um bloco não corrompe uma malha em andamento) |
| Upload para a GPU | arena persistente (128 MB de vértices + 32 MB de índices), sem criar/destruir buffers; no máximo 2 uploads e 2 ms por quadro |
| Salvar o jogo | thread `session-save`; autosave a cada 30 s em vez de a cada 300 ms |

Os workers rodam com prioridade abaixo do normal, e a quantidade deles depende do
número de núcleos (`core::threads::worker_split`): dois núcleos ficam sempre livres
para o desenho e o driver de vídeo. Chunks fora do campo de visão não são desenhados.

### Medição (i5-4590, 4 núcleos sem SMT, RX 580; seed 12345; 45 s de caminhada)

| Versão | p50 | p95 | p99 | máx | quadros > 50 ms |
| --- | --- | --- | --- | --- | --- |
| Antes da prioridade/tamanho dos workers | 16,6 ms | 22,1 ms | 112,7 ms | 895,7 ms | 48 de 2 194 |
| Final | 16,7 ms | 17,9 ms | 18,3 ms | 92,8 ms | 1 de 2 515 |

Reprodução: `AETHER_FRAME_LOG=frames.csv AETHER_BENCHMARK_SECONDS=45 aether_engine 12345 --play --save-dir <pasta nova>`.

Observação: durante os testes o disco C: estava **sem espaço livre** (0 bytes),
o que pode causar pausas do sistema/driver fora do controle do jogo.

## Itens e inventário

- Todo bloco registrado (124 biomas, substratos, rochas, minério, metais, flora) é um item com nome e categoria (`items.rs`). Ar não é item.
- 36 slots, pilhas de 64. Com o inventário cheio, o bloco minerado cai no chão e é recolhido ao se aproximar (o bloco não se perde). Os itens no chão são salvos por planeta em `items-<seed>.ron`.
- **Criativo (F6):** catálogo com busca, blocos infinitos, mineração instantânea, voo (G), sem dano, oxigênio ou peso. O inventário de sobrevivência fica guardado e volta intacto ao sair do criativo.

## Viagens

Ciclo jogável pelo painel **N**: escolher um planeta ou sistema → a nave-mãe chega em órbita de 250 km →
**DESCER** (SSTO assistida de 8 s; o terreno do destino começa a carregar no
primeiro quadro) → explorar → **SUBIR E REACOPLAR**. Também funciona com F dentro da
nave-mãe em órbita. Casco (incluindo buracos e construções), inventário, modo
criativo e vitais são preservados; cada planeta mantém suas próprias edições.
O save guarda seed mestre, planeta ativo, posições e órbita; saves antigos continuam carregando.

Limites: a subida e a descida são interpolações assistidas, não simulação orbital;
o salto entre sistemas é instantâneo.

## 20 biomas novos (ids 140–159)

Floresta de Samambaias Negras, Bosque de Micélio Violeta, Manguezal de Sílica Azul,
Tundra de Cristais de Amônia, Dunas de Vidro Solar, Cânions de Hematita, Agulhas de
Obsidiana, Estepes de Enxofre Dourado, Salinas de Carbonato, Pradarias de Líquen
Esmeralda, Mesas de Cobre Oxidado, Fiordes de Gelo Cobalto, Pântanos de Turfa
Carbônica, Jardins de Quartzo Rosa, Selva de Cipós Ferruginosos, Escarpas de
Calcita, Campos de Gêiseres Criogênicos, Deserto de Fuligem, Savanas de Esporos
Dourados, Vales de Basalto Lunar. Cada um tem cor, textura própria, item e posição no
clima; um teste garante que todos aparecem na geração. Os ids 130–133 (flora) não foram reutilizados.

## Diagnóstico

`AETHER_SMOKE_SCENARIO=travel|creative` executa o ciclo completo dentro do jogo;
`AETHER_CAPTURE_PATH=x.png` salva um quadro do próprio jogo.
