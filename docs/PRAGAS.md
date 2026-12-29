# Epidemias das plantas

Uma praga pode atravessar um mundo nas botas do explorador, avançar por décadas e
ser contida. Regras em `src/plague.rs`; no jogo, `src/game/plague.rs`; painel em
`src/rendering/plague_ui.rs`. Vale para mundos vivos de universos v14 ou mais
novos. O terreno não muda e saves antigos abrem com tudo vazio.

## De onde vem

As clareiras abertas por praga (sucessão ecológica) soltam esporos nos primeiros
4 anos. Andar 12 s nelas, ou na borda doente de uma praga, enche as botas de
esporos. Eles vivem 40 minutos de caminhada e dormem enquanto o traje está na nave.

- **Água:** 4 s nadando limpam as botas.
- **Nave:** a câmara de ar limpa o traje por 15% da bateria (página Expedição).
- **Longe da origem** (1,5 km, ou outro planeta), andar e colher num campo pode
  começar um foco, se a temperatura for parecida (menos de 25 K de diferença).

## O que ela faz

| Praga | Mata | Quem sente mais |
|---|---|---|
| Ferrugem | capins e juncos | animais que pastam |
| Murcha | flores, samambaias e arbustos | voadores e gigantes herbívoros |
| Podridão | toda planta baixa | todos |

A frente avança de 30 a 80 m por ano, até cerca de 1,5 km. Atrás dela a terra se
recompõe pelas etapas da sucessão. Predadores perdem parte das presas. Na
frente, lavouras a céu aberto crescem a 40% do ritmo; estufas não sentem.
Áreas de estações de restauração com plantas resistem.

## Tratamento

1. Colha 5 plantas na borda doente: a Vesper entende a praga.
2. Faça biofungicida (item 982): 1 adubo, 4 fibras vegetais e 1 vidro dão 2.
3. Use no chão doente: de 1 a 4 doses, conforme o tamanho.

A frente para, o que secou se recupera no dobro do ritmo, e o traje deixa de
carregar esporos daquela praga.

## Onde aparece

Círculo no minimapa, painel em Expedição, previsão de chegada na estação
ambiental, notícias da volta e crônica. Focos são compartilhados com os amigos
(protocolo `/11`: todos precisam da mesma versão).

Criativo: `/praga` ou `/praga 10` (anos desde que chegou).

## Limites

- As árvores em blocos não adoecem.
- Só os exploradores levam pragas: animais e vento não criam focos novos.
- As pragas naturais continuam presas à sua clareira.
