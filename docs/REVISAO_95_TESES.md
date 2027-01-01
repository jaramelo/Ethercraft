# Revisão das 95 teses

Trabalho de 30/12/2026 a 01/01/2027, no branch `teses-95`, a partir do `main` 5597940. Terreno igual (v21). Rede `/22`: quem joga junto precisa da mesma versão.

Documentos: [fichas](audits/fichas_95_teses.md) · [antes e depois](audits/gameplay_baseline.md) · [mapa do sistema](audits/mapa_do_sistema.md) · [classes e recursos](audits/classes_e_recursos.md) · [decisões](decisoes/README.md) · [estilo da HUD](ESTILO_HUD.md)

## Por etapa

**A · Auditoria.** Diagnóstico: cada sistema tinha teste, a sessão inteira não. Decisão: pistas de teste permanentes (`game/playground.rs`) antes de mexer em física.

**B · Ciclo essencial.** Nadador sai da água; passo curto diz o motivo; recusas explicam; campo de treino; uma meta fixada. Resta: uma pessoa nova jogando.

**C · Navegação.** Bússola, minimapa, setas e marcadores na mesma mão da tela; norte sem salto; a vista não gira sozinha; mapa separa visto de estimado; rota com custo; detector com margem; catálogo com retrato, ficha, busca e comparação. Resta: assinatura própria por tipo de lugar no sensor.

**D · Nave.** Painel de voo, estado deduzido em um lugar, saída segura, nave pousada parada, chão até 3 km, fila cancelada em órbita. Batida forte gasta o casco; em falha a nave perde o turbo e parte do empuxo, mas sobe; conserta com aço ou na nave-mãe.

**E · Recursos.** Refinaria e pigmentos com receita; cadeia completa do chão ao item; matriz de 700 sistemas. Resta: linhas com esteiras.

**F · Gigantes do mar.** Presença, aviso, investida e retirada; observar completa a ficha sem matar e revela o ponto fraco da espécie. Os golpes, que só acertavam o meio do corpo, agora acertam de ponta a ponta. O cardume já fugia do gigante irritado. Resta: marcas que fiquem no lugar.

**G · Visual e som.** A cadeia de texturas é madura e foi mantida; cor média no chão distante; divisas sem tira; opção de menos clarão; cores comuns, com a opção para daltônicos valendo em todos os painéis. Som abafado pelas paredes no caminho.

**H · Rede, saves e determinismo.** Ordem de chegada não muda o terreno; inimigos desenhados entre dois passos; saves antigos abrem com os campos novos no valor padrão. Resta: duas redes reais.

**I · Sessão e fechamento.** Uma expedição inteira em teste e dez minutos automáticos no Windows. Resta: sessão longa com uma pessoa.

## O que não foi possível

- Jogo com alguém de fora, cronometrado.
- Duas máquinas em redes reais.
- Máquina mínima e Windows 10.
- Confirmar a referência "Project Exoverse": não achei página nem código; nada foi copiado.

## Próximos passos, por prioridade

1. Jogar 30 minutos com um amigo nas duas máquinas, com a mesma versão.
2. Dividir `run()` e `frame()`.
3. Trazer de volta os blocos junto com a cópia antiga do save. Só importa quando o arquivo principal se perde, e mexer nesse caminho arrisca os saves que hoje estão seguros.
