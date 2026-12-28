# Sonda de testemunhos

Um furo de 60 m traz uma coluna do chão e a história do lugar. Regras em
`src/strata.rs`; no jogo, `src/game/strata.rs`; painel em
`src/rendering/strata_ui.rs`. O terreno e o protocolo de rede não mudam, e saves
antigos abrem sem nenhum testemunho.

## Usar

Sonda (item 983): 3 lingotes de ferro, 1 fragmento de cristal e 1 vidro. Com ela
na mão, botão direito e 6 s parado sobre terra natural. Gasta 8% da bateria e
o barulho espanta animais a 70 m. Sair do lugar ou trocar de item perde o furo.

## A coluna

É o chão de verdade, metro a metro, com o que o jogador já cavou. Mostra camadas
de rocha, minérios e vazios com a profundidade exata.

## As camadas

| Camada | De onde vem | O que diz |
|---|---|---|
| Carvão, falha no pólen, areia grossa | incêndio, praga e vendaval da sucessão ecológica neste ponto | há quantos anos, de quanto em quanto tempo e quando será o próximo |
| As mesmas, mais finas | clareiras vizinhas, a até uns 1,3 km, trazidas pelo vento | as mesmas datas e a distância |
| Cinza | vulcões ativos a até 10 km | distância e dias até a próxima erupção |
| Poeira de basalto | montanhas ocas a até 1,8 km (v16+) | época em que o tubo entope |
| Gotas de vidro | cratera do grande impacto do planeta | distância |
| Tijolo, escória e plástico | as 3 ruínas mais próximas, a até 2,5 km (v9+) | distância |

Tudo sai das mesmas regras que mudam o mundo: a previsão acontece na data. Quando
isso ocorre durante uma viagem, a Vesper conta na volta.

Camada que veio de longe é mais grossa perto da origem. **Três furos a pelo
menos 250 m um do outro, fora de uma linha, acham a origem** e a marcam no
minimapa. É o mesmo cálculo dos sismógrafos.

## Limites

- Ficam guardados 24 testemunhos; o mais antigo sai quando chega outro.
- Em cavernas a sonda mostra a rocha, mas não há solo com datas.
- Chão construído, ruínas e basalto em colunas não podem ser perfurados.
- As visitas do jogador (mata derrubada, caça) não deixam camada.
- Os testemunhos são de cada jogador; os amigos não os recebem.
