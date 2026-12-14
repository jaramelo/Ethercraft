# Geração V2 — formação, ecologia e geologia

## Uso e compatibilidade

A nova geração aplica-se a **universos novos**, criados na biblioteca do jogo.
`mothership.ron` grava `generation_version: 2`. A ausência do campo seleciona a
versão legada, incluindo os sistemas visitados por salto. Não apagamos saves nem
reaplicamos geração sobre construções. Os arquivos existentes continuam válidos.
Universos legados continuam com as 40 classes e suas regras originais.

## Sistema planetário

- Massa, luminosidade aproximada, idade e metalicidade da estrela alimentam o modelo.
- Arquiteturas compactas e extensas, espaçamento geométrico com variação e órbitas
  não cruzadas; isso **não** é uma demonstração de estabilidade gravitacional.
- Fluxo recebido define temperatura de equilíbrio; aquecimento atmosférico
  simplificado diferencia mundos rochosos, gelados, secos e venusianos.
- Linha de gelo de referência e metalicidade influenciam gigantes/sub-Netunos.
  A possibilidade de gigantes internos representa migração, não a simula.
- Gravidade vem de raio e densidade média, não de um sorteio independente.
- Gigantes e sub-Netunos são destinos orbitais sem chão voxel e sem pouso SSTO.
  O globo orbital usa bandas atmosféricas em vez de biomas de solo.
- A temperatura final é codificada com a classe na seed, para todos os workers
  reconstruírem o mesmo contexto sem registro global. Esse formato deve permanecer
  estável dentro da versão de geração.
- Líquidos têm janelas aproximadas de temperatura/pressão. As janelas de misturas
  não substituem diagramas de fase; a temperatura global não representa cada latitude.

### Escolhas deliberadas de diversão

O primeiro mundo do sistema inicial é terrestre, com 288 K. Isso é uma seleção
de ponto inicial, não uma afirmação de que todas as estrelas têm uma Terra.
Os demais sistemas não recebem essa garantia. Metalicidade aumenta a chance de
gigantes, mas não torna toda rocha um minério metálico. As probabilidades são
parâmetros de jogo inspirados na literatura, não frequências universais medidas.

## Ecologia

- Máscaras de floresta (~260 m), clareiras (~55 m), umidade (~180 m), arbustos
  (~28 m) e grama (~19 m) são campos contínuos 3D na esfera.
- Distribuição de espécies em manchas, variação por indivíduo e pontos de árvores
  deslocados para evitar fileiras. Encostas íngremes e formações locais rejeitam raízes.
- Troncos com galhos e copas secundárias; preservação dos quatro planos de flora.
- Cobertura do chão varia com floresta/umidade. Arbustos favorecem bordas; fungos
  favorecem áreas úmidas e arborizadas; grama tem máscara independente.
- Grama baixa usa pequenos tufos em malha de props construída no worker. Ela não
  é um novo bloco de textura cruzada nem uma simulação de sucessão ecológica.
- Flora não aparece onde as condições de habitat rejeitam temperatura/pressão.

## Geologia e recursos

Províncias basálticas, sedimentares, cristalinas, máficas e glaciais controlam a
rocha encaixante. O gerador combina campos de veios e lentes com profundidade:

- ferro/cobre comuns, sem obrigar outro sistema para todos os materiais básicos;
- carbono concentrado em bacias de mundos apropriados, não carvão em gelo puro;
- estanho/cristais associados a embasamento cristalino;
- ouro mais profundo associado ao campo térmico em províncias vulcânicas;
- gelo até ~65 m em crostas glaciais, com rocha/minérios abaixo.

O scanner mostra a província e a cobertura potencial do destino. São pistas,
não garantias de minério exatamente sob o marcador. Não implementamos tectônica
de placas, química mineral quantitativa nem evolução geológica em tempo real.

## Pequenas formações

Afloramentos estratificados e fontes termais são geometrias voxel determinísticas.
Cada chunk avalia os mesmos pontos de origem globais, sem escrever nos vizinhos.
Fontes exigem terreno seco, baixa inclinação, calor geotérmico e atmosfera adequada.
Elas têm bacia irregular, fundo e bordas minerais, salmoura aquecida, vapor leve e
dano térmico. Não há promessa de metais preciosos em cada fonte.

Essas microformas são aplicadas aos chunks; o anel de terreno distante ainda usa
o relevo macro. Não há rios conectados, fontes com recarga hidráulica ou simulação
completa do transporte de calor. Tapetes bacterianos e geoquímica hidrotermal
detalhada ainda não foram implementados.

## Desempenho e validação

O streaming V2 calcula relevo, bioma e província uma vez por coluna radial de
32 blocos, reutilizando esses dados na coluna. Geometria de props e descoberta
de fontes ficam no worker. Partículas de vapor têm emissão e quantidade limitadas.

Capturas reais: `target/worldgen-v2-forest-day.png` e
`target/worldgen-v2-spring-day.png`. Os cenários procuram lugares naturalmente
gerados, pousam, ajustam o horário para dia local e retornam à nave-mãe.
`AETHER_SMOKE_SCENARIO=offsite`, `AETHER_WORLDGEN_SCENE=forest|spring|rock`.

Última medição da seed 4242, captura em 1280×720, incluindo descida/retorno:

| Cenário | p50 | p95 | p99 | Máximo | mesh-main máximo |
| --- | --- | --- | --- | --- | --- |
| Floresta | 16,80 ms | 18,98 ms | 22,70 ms | 46,46 ms | 9,44 ms |
| Fonte termal | 16,73 ms | 17,59 ms | 20,21 ms | 68,64 ms | 8,03 ms |

Uma execução anterior da floresta teve p99 58,04 ms, máximo 226,35 ms e
mesh-main máximo 716,54 ms. A variabilidade permanece: estes testes não provam
que os engasgos anteriores foram resolvidos nem são comparação A/B com o mundo V1.

## Limites do escopo

Não há formação N-body, população astronômica calibrada, luas orbitais novas,
coleta atmosférica, evolução de biosferas nem arquitetura galáctica realista.
As classes especulativas do catálogo antigo não são sorteadas equiprovavelmente
no modelo novo. Não copiados código ou assets dos jogos usados como referência.

## Referências conceituais

- NASA, famílias planetárias: https://science.nasa.gov/exoplanets/planet-types/
- ESA, evolução dos rochosos: https://www.esa.int/Science_Exploration/Space_Science/How_Venus_and_Mars_can_teach_us_about_Earth
- Ocorrência e linha de gelo: https://iopscience.iop.org/article/10.3847/1538-4357/ab0300
- USGS, depósitos hidrotermais: https://www.usgs.gov/publications/porphyry-and-epithermal-mineral-deposits
- Minecraft, árvores: https://minecraft.wiki/w/Tree_definition
- Hytale, geração 2026: https://hytale.com/news/2026/1/2026-01-05-the-future-of-world-generation
- Vintage Story, árvores: https://wiki.vintagestory.at/Modding:Trees
