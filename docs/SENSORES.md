# Sismógrafos, estações ambientais e terremotos

- Terremotos: `src/universe/quakes.rs`. Aparelhos e geometria: `src/sensors.rs`. Em jogo: `src/game/sensors.rs`. Painel e marcas no minimapa: `src/rendering/sensors_ui.rs`. O terreno não muda.
- Blocos: Sismógrafo (1174) e Estação ambiental (1175), na categoria Ciência. Até 64 aparelhos por jogador, somando todos os planetas. A leitura chega em qualquer lugar do mesmo planeta. Cada um leva 20 s para calibrar e não sabe nada do que veio antes.

## Terremotos (mundos da worldgen v10 em diante)

- Saem da semente e do dia local, como o tempo e as erupções. Nada é gravado.
- Falhas: uma célula de 6 km pode ter uma, que rompe uma vez a cada 1 a 7 dias locais. Magnitude de 3,0 a 6,6; cada grau a mais é dez vezes mais raro.
- Magma: 24 tremores nos 3 dias antes de cada erupção, cada vez mais fortes e mais próximos.
- Intensidade sentida: magnitude menos 1,9 × log10(1 + distância / 400 m). A partir de 2,3 a câmera treme. Acima de 3,2, a mais de 5 m de profundidade, cai uma pedra do teto: agachar protege.
- As ondas são lentas de propósito: 350 m/s a que treme, 700 m/s a primeira, que só os aparelhos sentem. Essa diferença é o tempo do aviso da Vesper.

## Sismógrafo

- Escuta terremotos até (magnitude − 2) × 2 km, no máximo 10 km; magma até 10 km; ninhos de vermes e rotas de gigantes até 5 km.
- Um aparelho só sabe a distância. Dois a pelo menos 250 m deixam dois lugares possíveis. Um terceiro fora da linha entre eles resolve (`sensors::locate`).
- Origem achada: triângulo laranja no minimapa. Um vulcão mostra em quantos dias entra em erupção. Cada vulcão ou gigante achado vale 25 XP uma vez.

## Estação ambiental

- Mede temperatura, pressão e vento, prevê as próximas mudanças do tempo e a próxima tempestade extrema em até 3 dias locais, com a mesma conta que decide o tempo de verdade.
- Universos v14 em diante: conta espécies, estado do ecossistema e clareiras em 1,5 km. Na volta de uma viagem longa, as estações longe do pouso contam o que atingiu a mata.
- A menos de 1,5 km dela, a Vesper avisa da mudança do tempo com até um minuto de antecedência.

## Para testar

- Criativo: `/tremor` ou `/tremor 6` rompe uma falha a 3 km (só na sua máquina).
- Protocolo de rede `/8`: os aparelhos são compartilhados, e todos precisam da mesma versão. Saves antigos abrem sem aparelhos.
