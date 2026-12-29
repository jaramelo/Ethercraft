# Multiplayer pelo Radmin VPN ou rede local

1. Todos instalam o Radmin VPN e entram na mesma rede dele.
2. Quem recebe entra no próprio mundo, aperta **Esc → Amigos → Abrir com Radmin
   VPN ou rede local**.
3. Os outros abrem **Jogar com amigos** no menu inicial. O mundo aparece na lista;
   clicam em **Entrar**.
4. Se o Firewall do Windows perguntar, permita também em redes públicas.
5. Se não aparecer, digite o IP do anfitrião (começa com `26.`).

Todos precisam da mesma versão do jogo (rede `/21`). O convite pela internet
continua funcionando, sem Radmin.

**Segurança:** com a opção marcada, qualquer pessoa daquela rede do Radmin (ou
da casa) entra sem convite. Desmarque para voltar a aceitar só quem tem convite.
"Remover" bane o jogador até o convite ser trocado.

**No jogo:** o quadro à direita mostra vida, distância e ping dos amigos; Tab
mostra a lista. Só o anfitrião cria planetas e espécies; os convidados os veem e
podem viajar até eles.

## Por dentro
`net/lan.rs`: o anfitrião responde em UDP 24570 (ou até 24573) só a endereços de
rede particular ou de VPN. O pedido é do tamanho da resposta ou maior, para não
servir de amplificador. A partida usa a mesma conexão QUIC cifrada de sempre,
direto no endereço que respondeu, sem servidor externo.

**Testado:** duas cópias do jogo no mesmo computador, uma achando a outra e
entrando sem convite. **Não testado:** dois computadores com o Radmin VPN real.
