# V3 — primeira etapa da próxima rodada de geração

## Escopo concluído

- Drenagem local na cubesphere: fontes em regiões suficientemente úmidas,
  caminhos por nós compartilhados estritamente descendentes, trechos que se
  encontram e pequenas lagoas em mínimos locais.
- Leitos escavados e margens sedimentares, compartilhados por geração voxel,
  consultas analíticas, colisões, líquidos, vegetação e anel macro local.
- Raízes expostas, algumas árvores mortas e troncos caídos nas novas florestas.
- Rejeição de resultados de mesh que ficaram obsoletos após uma edição.
- Instrumentação `[MESH SPIKE]` para distinguir custo de upload do restante do
  trabalho principal; a instrumentação não implica que as travadas foram resolvidas.
- O globo e o scanner de biomas usam relevo macro, evitando calcular milhares
  de planos de drenagem subpixel e expulsar o cache da região do jogador.

## Compatibilidade

Somente universos novos usam `generation_version: 3`, com marcador de seed A373.
Ao abrir saves V2, os planetas mantêm o marcador A372 e não recebem rios nem as
novas variações de árvores. Os saves sem versão continuam no modelo legado.
Nenhum arquivo de mundo existente é apagado, convertido ou regenerado à força.

## Algoritmo e limites

O sistema é uma aproximação procedural de cabeceiras, não hidrologia continental.
Cada fonte percorre no máximo 24 arestas e 900 m. Os caminhos seguem a maior
descida entre vizinhos de uma grade de 32 m em coordenadas de face da esfera.
Não se usa um heightmap XZ substituindo o planeta. Descida estrita impede ciclos.

Os trechos que alcançam o mesmo nó compartilham geometria e cota de água. Mínimos
locais podem receber lagoas rasas. O limite de percurso ainda pode terminar um
riacho sem conexão até o mar: não há garantia de rede continente–oceano, balanço
de vazão, infiltração, erosão evolutiva ou escoamento dinâmico das águas geradas.
Corredeiras seguem o perfil voxel; cachoeiras com representação específica e
efeitos próprios não foram adicionadas.

Planos locais usam tiles mundiais de 512 m apenas como índice de cache. As fontes
e os caminhos são determinados por coordenadas globais/face, não pelo tile ou
pela ordem de geração. O cache compartilhado tem limite de 48 planos; construção
ocorre fora do mutex. Nós/cotas não dependem do tempo nem de aleatoriedade de frame.
Um teste verifica a mesma geometria em tiles vizinhos.

## Validação

- Testes de descida/ciclos nas seis faces e próximo de uma costura.
- Igualdade de trecho de drenagem nos tiles vizinhos.
- Testes de preservação de planetas V2 e rejeição de água em mundos incompatíveis.
- Capturas reais: `target/worldgen-v3-river.png`, `target/worldgen-v3-forest.png`.
- Cenário: `AETHER_SMOKE_SCENARIO=offsite`, `AETHER_WORLDGEN_SCENE=river|forest`.
  Procura um local gerado, pousa, captura em horário diurno local e retorna.

Medição inicial na seed 4242, 1280×720, incluindo pouso/retorno:

| Cenário | p50 | p95 | p99 | Máximo | mesh-main máximo |
| --- | --- | --- | --- | --- | --- |
| Riacho/lagoa | 16,69 ms | 17,29 ms | 17,80 ms | 40,74 ms | 9,38 ms |
| Floresta | 16,70 ms | 17,24 ms | 17,55 ms | 38,49 ms | 9,19 ms |

Essas medições não são comparação A/B com a V2 e não cobrem todas as seeds ou
pressões de memória. A imagem inicial da água mostrou margens voxel abruptas;
a apresentação visual da drenagem ainda necessita refinamento.

Validação final: **199 testes passaram**, Clippy sem avisos e build release
atualizada. Repetição do cenário de água após o filtro de umidade: p50 16,70 ms,
p95 17,23 ms, p99 17,64 ms, máximo 39,34 ms, mesh-main máximo 8,75 ms.
Captura correspondente: `target/worldgen-v3-river-final.png`.

## Ainda pendente da lista maior

Rios continentais, grandes lagos com saídas garantidas, erosão e transporte de
sedimentos, falhas/intrusões geológicas detalhadas, tapetes bacterianos, novas
luas orbitais, anéis/cinturões exploráveis, coleta atmosférica e uma bateria
longa de progressão em sobrevivência. Esta etapa não completa esses sistemas.
