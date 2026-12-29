# Arcas caídas (worldgen v21)

Antes da Guerra no Céu, arcas da Diáspora levavam sementes e embriões. Algumas pousaram mal. Séculos depois, a carga tomou o casco.

**Onde:** mundos vivos de universos novos (v21), em geral entre 4 e 50 km do ponto de pouso. Universos antigos não mudam: a v20 e as anteriores continuam congeladas. Criativo: `/tp arca`.

## O lugar

- Casco de uns 115 m, partido em duas metades. Entra-se a pé pela rachadura.
- **Nave central:** terra e mato sobre o convés, trepadeiras, colmeias e quatro árvores, cada uma sob um buraco do casco.
- **Porão:** escuro, com fungo no chão e cogumelos-lanterna. Escadas de aço ligam os dois andares.
- **Ponte, na proa:** o diário do piloto e um baú de relíquia. Há mais dois baús no porão.
- **Núcleo de cultivo, no porão da popa:** as lâmpadas dele mantêm a mata viva desde a queda.

## O tempo

| O que você faz | O que encontra na volta |
|---|---|
| Nada | A mata cresce devagar: leva de 25 a 85 anos para sair do casco |
| Põe uma Célula de radioisótopo no núcleo (botão direito) | Por 60 anos ela cresce quatro vezes mais depressa e forma uma mata em volta da nave |
| Arranca o núcleo | Em 12 anos caem todas as folhas; ficam os troncos secos |
| Devolve o núcleo ao pedestal | O que tinha raiz rebrota em 10 anos |

Com a mata fora do casco, a arca vira refúgio: a cada 15 anos, uma espécie que tinha sumido da região volta. Aves dão voltas sobre ela enquanto há folhas.

O que alguém construiu, plantou ou cortou não é refeito: só muda a célula que ainda está como a arca a deixou.

## Por dentro

- `universe/hulk.rs`: a forma sai do hash do lugar; a mata, de dois números (quanto cresceu, quanto secou).
- `game/hulk.rs`: núcleo, diário, notícias, atlas e página Expedição. As mudanças de cada pedaço do terreno são calculadas fora da linha principal.
- Memória do universo: `arks` e `ark_rooms`. Saves antigos abrem com as duas vazias.
- Blocos novos: Núcleo de cultivo (1185), Cogumelo-lanterna (1186) e Chapa com musgo (1187). Rede `/20`.

## Limites

- De longe aparece só a silhueta do casco, sem as árvores.
- Os animais terrestres não têm caminhos próprios dentro da nave.
