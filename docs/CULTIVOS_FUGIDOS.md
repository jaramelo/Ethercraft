# Cultivos fugidos

Plantas projetadas em laboratórios antigos seguem se reproduzindo séculos depois
de seus criadores. Regras em `src/universe/feral.rs`; no jogo, `src/game/feral.rs`;
painel em `src/rendering/feral_ui.rs`. Vale para mundos vivos de universos v14 ou
mais novos. Nenhum bloco do terreno muda, em nenhum universo.

## De onde vêm

Metade das instalações com núcleo (complexos, cidadelas, cidades e Grandes
Estruturas) criou uma planta própria. Enquanto o núcleo tem energia, os drones a
seguram. Quando ele apaga, ela foge: em 240 anos sem energia, toma de 420 a 950 m
em volta. Umas já fugiram antes de você chegar, outras vão fugir enquanto você
viaja. A conta usa os anos sem energia que cada instalação já guardava, então
décadas de viagem não custam nada e olhar mais vezes não muda o resultado.

| Cultivo | Para que foi feito | Animais no campo | Colheita, depois de estudado |
|---|---|---|---|
| Cereal de colônia | alimentar sem ninguém cuidar | os que pastam aumentam, os outros saem | sementes de lavoura do lugar |
| Planta mineradora | tirar metal do solo | quase todos vão embora | cobre e ferro brutos |
| Planta-lampião | iluminar ruas | os que voam aumentam, os outros saem | esporos luminosos |

## O que dá para fazer

1. **Estudar:** colha 5 plantas do campo. Depois disso, cerca de 1 em cada 7
   também rende o produto da tabela.
2. **Deixar crescer** e aproveitar a colheita, perdendo os animais do lugar.
3. **Conter:** no núcleo da instalação, assuma o controle, instale uma célula RTG
   e escolha *Conter o cultivo*. Cada ano dos drones desfaz 8 de avanço, então o
   pior caso leva 30 anos. Se a energia acabar, o avanço recomeça.
4. **Proteger:** o centro de uma estação de restauração com plantas completas
   resiste ao campo.

## Onde aparece

Círculo no minimapa (rosa: avança; verde: a instalação tem energia), página
Expedição, atlas vivo, painel do núcleo, notícias da volta e crônica. As
instalações e suas ordens já eram compartilhadas; a ordem nova pede o protocolo
`/13`, então todos precisam da mesma versão. O estudo é de cada jogador.

Criativo: `/tp cultivo` e `/anos 30`.

## Limites

- Só as plantas baixas são trocadas: árvores em blocos e plantações ficam.
- Onde nada cresce, o campo não aparece.
- Os drones não são vistos cortando; o recuo é visto ao voltar.
