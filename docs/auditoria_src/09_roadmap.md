---

# CAPÍTULO 9 — ROADMAP E CRITÉRIOS DE ACEITE

## 9.1 Estado atual das fases

| Fase | Conteúdo | Estado nesta auditoria |
|---|---|---|
| **P1** | Economia de elementos (41 itens, ids 310–350) | **Feita** |
| **P2** | Impressora Fab-Core Mk I–IV | **Feita** |
| **P3** | Bancadas por tier, substituição de receitas, migração de saves | **Feita** |
| **P4** | Trajes Mark 0–V e cinco perigos por planeta | **Feita** |
| **P5** | Ferramentas Mark I–VI e drone auxiliar | Pendente |
| **P6** | Nave que cresce, módulos visíveis e ligação com a campanha | Pendente |
| **P7** | Final da campanha e modo livre premiado (proposta desta auditoria) | Proposta |

As fases P1–P4 estão implementadas e testadas. O problema não é que faltou conteúdo: é que **o conteúdo não foi religado à campanha nem à interface**. Por isso, a primeira entrega do roadmap não é P5 — é uma “P4.5” de correção de alinhamento.

## 9.2 P4.5 — Alinhamento (antes de P5)

**Duração estimada:** 1 sprint (5–7 dias). **Itens:** M01–M14, M29, M30, M40.

### Escopo

1. Campanha exige marcos industriais (M01, M07, M10).
2. Núcleo Estelar movido para o Fabricador Mestre e textos corrigidos (M02, M09, M11).
3. Orientação da Vesper e `PROGRESSAO.md` reescritas (M03).
4. Quatro comentários defasados corrigidos (M04).
5. Elementos órfãos e recursos 294–299 ganham destino (M05, M06).
6. HUD de perigos, dose e marcador de morte (M29, M30, M40).
7. Aviso persistente de erro de save (M08).

### Critérios de aceite

- [ ] `campaign_requires_industrial_milestones` passa e falha se algum requisito for removido.
- [ ] Nenhuma diretriz de campanha cita uma estação inexistente.
- [ ] `grep` por `0,5 m`, `10 chunks` e `Forja de Precisão` em código/doc retorna zero ocorrências não históricas.
- [ ] Todos os 41 elementos aparecem em algum tooltip com origem ou uso.
- [ ] Um jogador novo consegue ver os cinco perigos e a dose sem abrir o inventário.
- [ ] `cargo test` continua com 0 falhas e `universes_before_v8_are_frozen` intacto.
- [ ] Nenhum arquivo em `D:\aether_engine\saves\` foi modificado pelos testes.

### Riscos

| Risco | Mitigação |
|---|---|
| Mudar a receita do Núcleo quebre um save em andamento | Manter item 570 existente; só mudar a estação exigida e o texto, com fallback via `#[serde(default)]` |
| Novo requisito de campanha frustre quem já avançou | `current_stage` é derivado de progression acumulada; nada é rebaixado |
| HUD poluído | Uma linha de telemetria colapsável, desligável em Preferências |

## 9.3 P5 — Ferramentas Mark I–VI e drone

**Duração estimada:** 2–3 semanas. **Itens:** M37–M39, M41, M42, mais o conteúdo novo abaixo.

### O que entregar

| Ferramenta | Mark | Efeito novo (não só número) |
|---|---|---|
| Picareta | I–VI | Revela veios num raio crescente no geoscan |
| Pá | I–VI | Cava 3×3 a partir do Mark III |
| Machado | I–VI | Derruba a árvore inteira a partir do Mark IV |
| Espada | I–VI | Aparo com janela maior e custo de estamina menor |
| Lança | I–VI | Empurrão que interrompe ataque a partir do Mark III |
| Drone auxiliar | I–IV | Coleta automática de drops; Mk II ilumina; Mk III carrega; Mk IV analisa |

**Regra de ouro:** o drone é a parte que muda o loop. Ferramentas que só aumentam dano são uma tabela de números; o drone dá ao jogador um motivo para voltar ao lugar onde esteve.

### Critérios de aceite

- [ ] Seis níveis por ferramenta, com IDs novos e nomes próprios, sem remover 500–523.
- [ ] Cada Mark tem pelo menos um efeito verificável por teste.
- [ ] O drone obedece a um limite de distância e não coletar itens de baú ou de outro jogador.
- [ ] O drone não é salvo como entidade hostil; nada hostil entra no save (contrato atual).
- [ ] Ferramentas antigas continuam funcionando e reparáveis.
- [ ] `cargo test` sem falhas; nenhuma mudança em `star_system.rs` que afete v0–v7.

### Riscos

- **Inflação de catalogação:** 36 ferramentas novas agravam o problema de 36 slots. Mitigação: efeitos por Mark, não itens separados por Mark — usar durabilidade e atualização do mesmo item.
- **Drone trivializar a coleta:** limite de alcance e bateria; o jogador precisa recarregar na nave.

## 9.4 P6 — A nave viva

**Duração estimada:** 3–4 semanas. **Itens:** M19, M20, M43–M47, M45.

### O que entregar

| Módulo | Função | Bancada de origem |
|---|---|---|
| **Oficina** | Montagem + Forja a bordo | Fabricador Mestre |
| **Laboratório** | Química + Eletrônica a bordo | Fabricador Mestre |
| **Enfermaria** | Cura passiva e antitoxinas | Estação de Trajes |
| **Estufa** | Cultivo com luz artificial | Bancada de Montagem |
| **Depósito** | 40 slots virtuais na nave | Fabricador Mestre |

### Critérios de aceite

- [ ] Cada módulo é um bloco grande colocado numa das três salas vazias.
- [ ] A nave persiste os módulos no `MothershipSave` e sobrevive a saída/recarregamento.
- [ ] Um jogador consegue fabricar um traje Mark I sem pousar, **se tiver os materiais a bordo**.
- [ ] O depósito não pode ser acessado de outro planeta; exige estar na nave.
- [ ] Salas vazias continuam vazias em saves antigos; nenhum módulo é injetado retroativamente.
- [ ] Teste `mothership_ron_roundtrip_preserves_grid_and_nav` estendido para módulos.

### Riscos

- **Quebrar saves:** o `MothershipSave` já usa `#[serde(default)]`; novos campos devem seguir o padrão.
- **Casco ficar apertado:** salas de 3×3 m já comportam um módulo; não é preciso aumentar o casco de 37×9×61.
- **Perder o gargalo de superfície:** manter recursos exclusivos e elementos só mineráveis em planetas.

## 9.5 P7 — O final e o modo livre

**Duração estimada:** 1–2 semanas. **Itens:** M28, M49, M50, M51.

### O que entregar

1. Instalação do Núcleo Estelar na ponte (um bloco de objetivo).
2. Alinhamento do transponder com câmera cinematográfica de 60–90 s.
3. Salto final à órbita terrestre com a Estação Meridiano no horizonte.
4. Créditos com o registro 18 e o ano 6700.
5. Modo livre com marcador “Campanha concluída” e diário de viagem.

### Critérios de aceite

- [ ] A sequência é pulável com Esc e não bloqueia o save.
- [ ] O jogador pode continuar jogando depois dos créditos, com inventário e nave intactos.
- [ ] A música 20 (“O Chamado da Terra”) toca na sequência final.
- [ ] Nenhuma mudança de geração: a Terra é uma cena, não um novo planeta no gerador.
- [ ] Teste de campanha cobre o epílogo com os marcos industriais.

### Riscos

- **Expectativa de “ir à Terra” de verdade:** o texto deve ser claro de que é um retorno simbólico na beta; não prometer sistema jogável.
- **Custo de câmera:** reutilizar a câmera orbital existente, sem sistema de cutscene novo.

## 9.6 Ordem recomendada de execução

```
Semana 1   P4.5 (M01–M14) + HUD (M29, M30, M40)
Semana 2   M15–M19 (primeira hora e mochila) + benchmark (M61)
Semana 3   M20, M43, M44 (nave) + M53, M54, M56 (acessibilidade/áudio)
Semana 4   P5 (ferramentas Mark e drone)
Semana 5   P5 (fechamento e testes) + P6 início
Semana 6   P6 (módulos e depósito)
Semana 7   P7 (final) + revisão de documentação (M70)
Semana 8   Estabilização: 0 falhas, benchmarks publicados, pacote beta novo
```

**Se o projeto tiver só mais uma semana de vida:** fazer P4.5 e parar. É o menor conjunto que transforma o jogo que existe no jogo que promete ser.

## 9.7 O que NÃO fazer

Para proteger o que já funciona, esta auditoria recomenda **não**:

1. **Não** alterar `formation.rs`, `formation_v8.rs` ou as funções de semente das versões 0–7.
2. **Não** escrever em `D:\aether_engine\saves\`, nem em testes.
3. **Não** apagar builds ou diretórios de staging antigos em `dist\`.
4. **Não** adicionar um décimo primeiro tipo de ruína antes de aprofundar uma catedral.
5. **Não** adicionar mundo novo antes de medir o p99 pós-v8.
6. **Não** transformar a campanha em lista de fetch quests; ela é boa justamente por ser derivada da exploração.
7. **Não** converter o drone em combate automatizado; ele é coleta e suporte.
8. **Não** prometer “ir à Terra” como conteúdo jogável na beta.
9. **Não** remover o reparo de ferramentas nem a tolerância a pouso sem traje adequado — são decisões de design corretas.
10. **Não** confundir esta auditoria com código: ela é diagnóstico. Nenhuma linha de jogo foi alterada por ela.

## 9.8 Conclusão

O Jaramelocraft tem um conteúdo muito maior do que a fama de beta sugere: 60.544 linhas de Rust, 140 arquivos, 389 testes, 600 itens, 166 receitas, 60 classes de mundo, 233 biomas, 41 elementos, 20 faixas procedurais, seis capítulos de campanha e um sistema de saves que sobrevive à corrupção. A P4 entregou trajes Mark e cinco perigos. Falta pouco — e o que falta não é mais conteúdo, é **conexão**.

A campanha não usa a progressão. A nave não usa as bancadas. O HUD não mostra os perigos. A documentação não acompanha o código. Quatro comentários mentem sobre números básicos. São quatro costuras mal costuradas numa peça que, no mais, está muito bem feita.

Costure-as primeiro. Depois venham as ferramentas Mark, o drone e a nave viva. O jogo já tem alma; falta acender as ligações.

---

**Fim da parte narrativa.** A partir daqui, os apêndices listam o conteúdo real extraído diretamente do catálogo e do código-fonte, sem interpretação: inventário de módulos, fichas de itens, receitas, classes, biomas, bens, marcas, testes, glossário e documentação original.
