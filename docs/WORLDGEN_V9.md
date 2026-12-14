# Worldgen v9 — em construção

**Estado (28/11/2026):** estrutura pronta. Primeiro conteúdo exclusivo: **mundos-semente**. Universos novos continuam nascendo em **v8**.

## Entregue
### Mundos-semente (`universe/seed_world.rs`)
- **Fundador por mundo:** cada mundo vivo v9 tem uma linhagem fundadora entre seis: roedores, aves canoras, quelônios, bovinos, felinos e primatas.
- **Nichos:** a família derivada ocupa pastadores, planadores, saltadores, predadores, encouraçados e metade dos nadadores do mar. Os rastejantes continuam sendo invertebrados companheiros; no mundo de gado, os planadores são as libélulas que vieram junto.
- **Arca da Diáspora:** um mundo vivo em quatro mantém a fauna mista.
- **Corpos coerentes com o nicho:** as ordens novas mapeiam para o corpo certo (`seed_world::anatomy_hint`). Um roedor predador ganha corpo de carnívoro; um roedor nadador, corpo fusiforme.
- **Dossiê (K):** a seção "Fauna deste mundo" traz o fundador, a origem, as famílias por nicho e a nota da Vesper sobre a radiação adaptativa projetada.
- **Testes:** cada fundador ocupa todos os nichos sem repetir gênero; só mundos vivos v9 recebem fundador; a fatia de Arcas fica entre 15% e 35%; as ordens novas geram o corpo do nicho.

### Fontes químicas para todas as famílias (`universe/formations.rs`, `rendering/spring_blocks.rs`)
- **Uma forma para todas:** cada fonte é um poço central, uma margem rasa, quatro anéis com riscos radiais de escoamento e terraços com borda. É 50% maior que a fonte termal da v8.
- **Química por mundo:** o tipo vem da família do bioma e da temperatura (`SpringKind::for_world`). O frio extremo decide antes da família, e os tapetes vivos exigem planeta vivo com água líquida.

| Tipo | Onde | Fluido | Anéis |
|---|---|---|---|
| Tapetes | Planeta vivo, 250–340 K | Salmoura quente (banho termal) | Verde, amarelo, laranja, ferrugem, sínter |
| Lava | Vulcânico acima de 600 K | Lava | Basalto, enxofre, óxido de ferro, gipsita |
| Enxofre | Vulcânico frio; hidrocarboneto quente | Enxofre fundido | Enxofre, óxido de ferro |
| Ácido (tipo Dallol) | Atmosfera densa | Solução ácida | Sulfato, enxofre, halita, óxido de ferro |
| Metano (tipo Titã) | Hidrocarboneto abaixo de 200 K | Metano-etano | Areia orgânica escura, tolina |
| Nitrogênio (tipo Tritão) | Abaixo de 90 K | Nitrogênio líquido | Gelo azul, geada, depósito de pluma |
| Amônia | 90–250 K | Amônia | Gelo azul, geada, pluma |
| Sal | Árido, de maré, gelado temperado | Salmoura | Halita, gipsita, óxido de ferro |
| Ocre | Metálico | Salmoura | Óxido de ferro, ocre, basalto |
| Urânio | Radiação | Salmoura | Autunita (brilha), gipsita |

- **Mundo sem ar** (abaixo de 600 Pa): a fonte vira uma **cratera de respiro seca** com as mesmas crostas, porque o líquido ferveria. A lava continua derretida, como em Io.
- **13 blocos novos (ids 817–829):** 4 tapetes, sínter, óxido de ferro, sulfato, gelo azul, geada de nitrogênio, depósito de pluma, areia orgânica escura, autunita e ocre. Todos podem ser minerados.
- **Na v8:** tudo segue igual, só com as fontes temperadas de antes.

### Partículas de ambiente por família (vale para v8 e v9)
- **Mundos vivos:** pólen.
- **Gelados:** pó de diamante.
- **Hidrocarbonetos:** tolina.
- **Áridos:** poeira.
- **Radiação:** íons verdes.
- **Metálicos:** reflexos.
- **Atmosfera densa:** névoa dourada.
- **Vulcânicos:** cinza, além das brasas.

## Como funciona
- **Carimbo:** cada planeta v9 leva o carimbo `0xA379` nos 16 bits altos do seed. A v8 usa `0xA378`.
- **Herança:** a v9 herda **tudo** da v8. As funções de recurso em `universe/formation.rs` (`modern`, `hydrology`, `subbiomes`, `geology`, `curated`, `scenic`, `v8`) incluem `0xA379`.
  - **Atenção:** `formation::v8(seed)` agora significa "v8 **ou posterior**".
- **Conteúdo exclusivo:** fica atrás de `formation::v9(seed)`. Sem esse portão, a mudança altera universos v8, e o teste abaixo falha.
- **Mesma formação:** um sistema v9 usa a mesma formação de planetas da v8 (`formation_v8::planets`) e depois troca o carimbo. Classe, temperatura, órbitas e tamanhos são idênticos; o que muda é o terreno, porque o seed é outro, e os recursos exclusivos da v9.

## Como testar
```powershell
$env:AETHER_WORLDGEN = "9"
```
Com a variável definida, todo **universo novo** nasce v9. Saves existentes sempre carregam na versão gravada.

O relatório de diagnóstico (`AETHER_SURFACE_REPORT`, usado nos cenários de teste) imprime `marker=0xa379 … v9=true`.

## Proteções
- `universes_before_v8_are_frozen`: universos v0–v7 não mudam.
- `v8_universes_are_frozen_for_v9_work`: impressão digital de 96 sistemas v8 e de um chunk de mundo vivo (terreno, ecologia e vegetação). Foi gravada em 28/11/2026, depois da rodada visual da Beta 0.02. **Nunca atualize esses valores para fazer um teste passar.**
- `v9_inherits_every_v8_feature_under_its_own_marker`: a v9 tem os mesmos planetas e o carimbo novo, e herda os recursos.

## Escopo proposto
Vem de `docs/MUNDOS_REFERENCIAS.md`. Cada item entra atrás de `formation::v9`.

1. ~~**Mundos-semente**~~: entregue. Pendente: comportamento próprio por fundador (bandos de aves, matilhas de roedores) e mais variantes por nicho.
2. ~~**Fontes termais em anéis coloridos**~~: entregue para **todas as famílias de planeta** (ver abaixo).
3. **Arcos naturais e pilares marinhos** com musgo e cipós.
4. **Estromatólitos** em mares rasos.
5. **Classes novas de bioma único**, uma por vez: Monção, Sargaço, Líquen, Pradaria, Neblina, Torres Cársticas, Tepuis, Cárstico Oco, Recife, Musgo-Esponja.
6. **Céu por planeta:** auroras, anéis planetários com sombra, lua gigante com eclipses.
7. **Objetos no chão por bioma** (lote 2 da triagem de micro-detalhes), se mexerem na geração.

**Fica fora da v9**, porque é só visual e já vale para a v8: pigmento pela estrela, árvores pela gravidade, relva em encostas, partículas, névoa de vale, chuva molhada, estrelas cadentes.

## Para fechar a v9
1. Implementar e jogar o escopo.
2. Gravar a impressão digital da v9 num teste `v9_universes_are_frozen`.
3. Trocar `formation::VERSION` para 9.
4. Escrever as notas da versão e atualizar este documento.
