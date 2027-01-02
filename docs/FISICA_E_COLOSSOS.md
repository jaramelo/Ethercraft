# Física e colossos

Explosões, mísseis, fogo, gases, colossos, aranhas de guerra, cometas, vulcões, fundo do mar e metrópoles.

## Como testar

Tudo está no criativo, na aba **Explosivos e colossos**, ou nestes comandos:

| Comando | O que faz |
| --- | --- |
| `/explodir 1..10` | põe a carga no chão à frente, com estopim |
| `/gas Cl` | abre um cilindro a 6 m (símbolo ou número atômico) |
| `/colosso 1..5` | chama um colosso; 5 é o leviatã |
| `/robo 1..4` | chama uma aranha de guerra: canhão, mísseis, lança-chamas, criogênica |
| `/cometas` | 40 s de chuva de cometas |
| `/vulcao` | leva ao vulcão natural mais próximo e o acorda |
| `/vulcao aqui` | faz nascer um vulcão ativo a 48 m |
| `/tp topo` | leva ao alto do colosso mais próximo |
| `/tp abismo` | mar aberto com mais de 90 m de fundo |
| `/tp termal` | fontes hidrotermais (universo v23 com mar) |
| `/tp metropole floresta`, `/tp metropole seca` | metrópole (universo v23) |

Para ver tudo sem sair do primeiro mundo: universo novo com a semente **2**.
Mundos quase só de água podem não ter metrópole; mundos secos não têm fontes.

Cargas e cilindros são arremessados com o botão direito. Maçarico acende, extintor apaga.
Fora do criativo, cargas e ferramentas têm receita; cilindros, só para os 41 elementos que o jogo já coleta.

## Explosões

| Nº | Carga | Efeito próprio |
| --- | --- | --- |
| 1 | TNT | cratera de 5 m |
| 2 | Feixe de dinamite | cratera de 8 m |
| 3 | Fragmentação | solta 8 cargas em volta |
| 4 | Incendiária | quase não cava, espalha fogo |
| 5 | Termobárica | onda larga e incêndio |
| 6 | Criogênica | congela água e chão, apaga fogo |
| 7 | Pulso | não cava; derruba máquinas e a bateria do traje |
| 8 | Perfuradora | poço de 24 m com câmara no fundo |
| 9 | Farol de meteoro | pedra cai do céu; cratera de 18 m com minério |
| 10 | Ogiva nuclear | cratera de 42 m, cogumelo, clarão, vidro e radiação por 3 min |

- Escombros voam e voltam a ser bloco onde caem.
- Cargas próximas disparam em cadeia.
- Baús, estações e aparelhos nunca são destruídos.
- Construção sem apoio agora cai com animação.

## Fogo

- Queima grama, folhas, madeira, tecido e carvão mineral; passa aos vizinhos, mais para cima.
- Chuva e água apagam. Sem ar não há fogo, salvo com oxigênio, flúor ou cloro no lugar.
- Chamas iluminam blocos e criaturas; até 8 luzes ao mesmo tempo.

## Gases

- 118 elementos, com massa, ebulição, átomos por molécula e cor de chama de tabelas.
- Peso e temperatura decidem se o gás sobe ou desce. Hidrogênio sobe; cloro escorre.
- Metais saem como vapor quente e viram poeira ao esfriar.
- Alcalinos acendem sozinhos no ar; gases nobres nunca queimam.
- Ebulição de superpesados é previsão. De férmio a roentgênio não há valor: a ficha diz isso.

## Colossos

| Nº | Nome | Tamanho em blocos |
| --- | --- | --- |
| 1 | Sentinela de Basalto | 60 de altura |
| 2 | Portador de Ferro | 250 de altura |
| 3 | Jardim Andante | 1.200 de altura, com mata nas costas |
| 4 | Atlas-Zero | 10.000 de altura |
| 5 | Leviatã Milenar | 1.000 de comprimento |

- Cada bloco existe: dá para pisar, escalar, minerar e explodir.
- Em mar fundo eles boiam: nunca afundam mais que 15% da altura.
- Quebre uma perna: ele cai de costas e mostra o núcleo. Quebre o núcleo: ele morre e paga.
- Em universos v23 eles também vivem soltos no mundo.

## Sangue de colosso

- Explosão, míssil ou picareta abrem feridas; buracos continuam pingando.
- O sangue forma poças. Pisar nelas cura e irradia. Fogo e explosão as incendeiam.
- Feridas maiores soltam o item. Ele cura 40 e dá 4 mSv, ou vira célula, núcleo de energia e míssil de sangue.

## Lança-mísseis

- Esquerdo dispara, direito mira, R recarrega. Quatro tiros por carga.
- Seis mísseis: explosivo, incendiário, criogênico, de pulso, antibunker e de sangue de colosso.
- Botão direito com um míssil na mão escolhe o tipo. Ele persegue inimigos perto da mira.
- As ogivas são feitas das cargas do jogo: TNT, incendiária, criogênica, pulso e perfuradora.

## Aranhas de guerra

| Arma | O que faz | Deixa cair |
| --- | --- | --- |
| Canhão | obus em arco que explode | TNT |
| Mísseis | três mísseis que perseguem | míssil explosivo |
| Lança-chamas | jato que queima você e o mato | míssil incendiário |
| Criogênica | raio que trava o passo, gasta bateria e apaga fogo | míssil criogênico |

- Guardam metrópoles e ruínas. Atiram em colossos por perto, e o pé do colosso as esmaga.
- No criativo só atacam colossos; `/regra inimigos on` faz atacarem você.

## Cometas e vulcões

- Meteoritos dos dias de chuva agora explodem e acendem fogo. Os grandes abrem cratera de 9 m com minério.
- Erupção natural ou chamada: fumaça, tremor, chuva de cinzas e bombas de lava que explodem.
- As bombas soltam gás de enxofre, que queima, e às vezes enxofre para fazer TNT.
- Cometas, bombas e aranhas ferem colossos, robôs e animais. Não cavam nem queimam o que alguém construiu; a lava também desvia.

## Terreno v23

- **Metrópoles:** 3,6 a 6,4 km de largura, ruas, torres com escada, baús e patrulhas. Metade florestada.
- **Fontes hidrotermais:** chaminés de enxofre, pirita e cobre a mais de 38 m de fundo.
- Só em universos novos. v0 a v22 não mudam.

## Limites

- Com amigos, os buracos e o fogo nos blocos são vistos por todos. Colossos, gases, clarões, mísseis e bombas de lava em voo, só por quem os tem na sua máquina.
- O corpo do colosso se move por partes rígidas; não se parte em dois.
- O gás não empurra nada e não atravessa chunks descarregados.
- Estes valores são de jogo: dano, vida dos colossos e raio das crateras.
