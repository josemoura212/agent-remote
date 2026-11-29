# Roadmap

[English](ROADMAP.md) · **Português**

O que pode vir a seguir no AgentRemote. São propostas, não promessas: o projeto é mantido quando dá, e tudo que mexe
em autenticação, na checagem de `Host`/`Origin` ou no que o app digita num painel segue as regras de
[CONTRIBUTING.md](CONTRIBUTING.md) e de [SECURITY.md](SECURITY.md).

Esforço: **P** (dias), **M** (umas duas semanas), **G** (um mês ou mais). Risco é o risco da própria mudança, para a
segurança ou para quem já usa.

- [Destaque: notificações](#destaque-notificações)
- [Agora](#agora)
- [Depois](#depois)
- [Talvez](#talvez)
- [Fora do plano](#fora-do-plano)

## Destaque: notificações

**Problema.** Hoje você só descobre que uma sessão pede permissão, fez uma pergunta, terminou ou travou abrindo o app.
Um controle remoto que não consegue chamar você obriga a ficar olhando para ele.

**Meta.** Web Push no app web para:

- um pedido de permissão ou uma pergunta esperando resposta;
- uma sessão que terminou o turno, encerrou sozinha ou parece travada;
- uma mensagem que a própria sessão do Claude manda ao dono, para chamar atenção ou avisar algo.

Três entregas, nesta ordem (itens 1 a 3 abaixo): HTTPS, as notificações, a mensagem iniciada pelo agente.

### O que a documentação diz

| Restrição | Fonte |
|---|---|
| iPhone e iPad: o Web Push só funciona para um app web adicionado à Tela de Início, a partir do iOS/iPadOS 16.4, com um manifesto cujo `display` seja `standalone` ou `fullscreen`. Uma página aberta numa aba do Safari não recebe. (O manifesto do app já é `standalone`.) | [WebKit: Web Push for Web Apps on iOS and iPadOS](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/) |
| Pedir permissão e assinar têm de vir de um gesto do usuário, como tocar num botão. | [WebKit](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/), [WebKit: Meet Web Push](https://webkit.org/blog/12945/meet-web-push/) |
| `userVisibleOnly` é obrigatório e push silencioso não é aceito: todo push tem de mostrar uma notificação, e quebrar essa promessa faz a assinatura ser revogada. | [WebKit: Meet Web Push](https://webkit.org/blog/12945/meet-web-push/) |
| O push exige um service worker ativo, e só um contexto seguro registra um. HTTPS e loopback (`localhost`, `127.0.0.1`) são seguros; HTTP puro em qualquer outro IP, inclusive um IP do Tailscale, não é. | [MDN: Push API](https://developer.mozilla.org/en-US/docs/Web/API/Push_API), [MDN: Secure contexts](https://developer.mozilla.org/en-US/docs/Web/Security/Secure_Contexts) |
| A mensagem passa pelo serviço de push do fabricante do navegador, e o app não escolhe qual. No iOS é o da Apple (libere `*.push.apple.com` se filtrar a saída de rede); o exemplo do web.dev usa um endpoint em `fcm.googleapis.com`. Então o daemon precisa de acesso de saída à internet, e o celular também. | [WebKit](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/), [web.dev: Push overview](https://web.dev/articles/push-notifications-overview) |
| O conteúdo viaja cifrado de ponta a ponta (RFC 8291, `aes128gcm`), então o serviço de push não o lê. Ele ainda vê o horário, o tamanho e qual servidor fala com qual assinatura. | [RFC 8291](https://datatracker.ietf.org/doc/html/rfc8291), seção 7 |
| O remetente se identifica com VAPID (RFC 8292): um JWT ES256 com `exp` de no máximo 24 horas e um contato `sub` opcional, que o serviço de push enxerga. | [RFC 8292](https://datatracker.ietf.org/doc/html/rfc8292) |
| O endpoint de uma `PushSubscription` é uma capability URL: saber qual é basta para enviar a esse app, então ele tem de ficar secreto. | [MDN: Push API](https://developer.mozilla.org/en-US/docs/Web/API/Push_API) |
| Um serviço de push deve aceitar pelo menos 4096 bytes. `TTL` é obrigatório, `Urgency` é opcional, e uma resposta `404` ou `410` quer dizer que a assinatura acabou e deve ser apagada. | [web.dev: Web Push protocol](https://web.dev/articles/push-notifications-web-push-protocol) |
| As notificações aparecem na Tela Bloqueada, na Central de Notificações e num Apple Watch pareado. O selo no ícone funciona em app web da Tela de Início, mas só aparece com permissão de notificação. | [WebKit](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/) |

Não conferido na documentação de desenvolvedor da própria Apple: versões novas do Safari também podem aceitar um
formato de push declarativo. Fica como ponto a avaliar depois, não como requisito.

### O caminho: HTTPS pelo Tailscale

Hoje o daemon fala HTTP puro no IP do Tailscale, e `src/http/guard.rs` só aceita um `Host` igual a
`RC_HOST:RC_PORT` e um `Origin` igual a `http://RC_HOST:RC_PORT`. O navegador trata essa origem como insegura, então
não há service worker nem push. O caminho proposto mantém o daemon como está e põe o Tailscale na frente:

1. No console de administração do Tailscale, ligue o MagicDNS e **Enable HTTPS**
   ([Tailscale: enabling HTTPS](https://tailscale.com/kb/1153/enabling-https)).
2. Rode `tailscale serve` no computador. Ele termina o HTTPS com um certificado que o Tailscale providencia e repassa
   para um servidor HTTP local; a documentação diz que só destinos `http://127.0.0.1` são aceitos
   ([Tailscale: Serve](https://tailscale.com/kb/1242/tailscale-serve)). O daemon ouviria em loopback, que o `RC_HOST`
   já permite.
3. Acrescente um ajuste, por exemplo `RC_PUBLIC_ORIGIN=https://<máquina>.<tailnet>.ts.net`, para a guarda aceitar
   exatamente esse `Host` e `Origin` além do par de hoje.

O que saber antes de escolher:

- **O nome da máquina vira público.** O Tailscale publica no log de Certificate Transparency o nome das máquinas que
  recebem certificado, e avisa para não ligar o HTTPS se algum nome for sensível. Renomeie a máquina antes. O
  certificado dura 90 dias, e os nomes do MagicDNS continuam acessíveis por HTTP puro.
- **Nunca use o Tailscale Funnel.** O Serve compartilha dentro da tailnet; o Funnel expõe o serviço à internet inteira.
- **Origem nova é pareamento novo.** O token fica no `localStorage`, que pertence a uma origem, e um app da Tela de
  Início guarda os próprios dados. Todo aparelho pareia de novo e o app da Tela de Início é adicionado de novo a partir
  do endereço novo.
- **O limite por cliente deixa de funcionar como foi pensado.** Atrás do `tailscale serve`, toda conexão vem de
  `127.0.0.1`, então o `MAX_PER_PEER` (32, em `src/server.rs`) vira um teto único para a tailnet inteira. Os limites
  teriam de passar para o aparelho, depois da autenticação.
- O HTTP puro no IP pode continuar para quem não quer HTTPS. O app detecta `window.isSecureContext` e esconde as
  notificações ali.
- De brinde: a API de área de transferência também exige contexto seguro (`web/src/lib/clipboard.ts` contorna isso hoje).

Terminar o TLS dentro do daemon com os arquivos do `tailscale cert` é possível, mas traz uma dependência de TLS e
trabalho de renovação sem ganho sobre o `tailscale serve`.

### O que muda na segurança

- **Um primeiro terceiro.** O README promete nenhum servidor de terceiros. O push significa o daemon fazer chamadas
  HTTPS de saída para o serviço de push da Apple ou do Google. Tem de vir desligado, ser ativado pelo dono e ficar
  documentado como exceção.
- **Metadados saem da máquina.** O conteúdo é cifrado, mas horário, tamanho e o vínculo daemon-assinatura ficam
  visíveis para o serviço de push.
- **Segredos novos.** A chave privada VAPID e o endpoint de cada assinatura ficam em `~/.config/agent-remote/` com
  modo `0600`, nunca em log nem em resposta da API. Uma assinatura pertence a um aparelho: `revoke` e "desconectar
  este aparelho" a apagam, e um `404` ou `410` do serviço de push também. O `sub` do VAPID é a URL do projeto, nunca
  um e-mail pessoal.
- **A guarda continua comparando por igualdade.** Uma origem HTTPS configurada, comparada inteira. Sem curinga, sem
  casamento por sufixo, e todo outro `Host` continua recusado (DNS rebinding).
- **O service worker faz uma coisa só.** Trata `push` e `notificationclick`, não tem handler de `fetch` e não guarda
  nada em cache, então nenhuma resposta da API nem token vai parar num cache. É servido de `/sw.js`, que a CSP
  (`script-src 'self'`) já permite.
- **O Safari proíbe push silencioso, então quem decide é o daemon, não o worker.** O worker tem de mostrar todo push que
  recebe. Para não avisar quem já está olhando o app, o daemon pula o aparelho que consultou nos últimos segundos.
- **Limites contra abuso.** Limite de taxa e deduplicação por sessão e por tipo; uma rajada de aprovações pendentes
  vira uma notificação com a contagem, que substitui a anterior.

### O que não pode ir no texto da notificação

O texto viaja pela Apple ou pelo Google e fica na Tela Bloqueada e no Watch. Ele é um texto fixo escolhido pelo tipo,
no idioma do app:

- "Uma sessão espera por você", "Uma sessão terminou", "Uma sessão parece travada", "Mensagem de uma sessão".
- No máximo um destino opaco para abrir (a rota do próprio app). Os detalhes carregam depois do toque, atrás do token.

Nunca no texto, no título nem no conteúdo: o comando, seus argumentos, um caminho de arquivo, conteúdo ou diff de
arquivo, o nome da sessão, a pasta ou o repositório, qualquer coisa que o modelo escreveu, erro ou saída de ferramenta,
link ou código de pareamento, token, nome da máquina. O que o agente escrever (item 3) não é confiável, como o
transcript: fica dentro do app, a menos que o dono ligue "mostrar o texto do agente na Tela Bloqueada", que vem
desligado, limitado em tamanho e filtrado com as mesmas regras de caracteres de controle e de direção de texto do
cartão de aprovação.

**Nada de botões Permitir ou Negar na notificação.** O cartão mostra o pedido inteiro para você nunca aprovar sem ver
([SECURITY.md](SECURITY.md)); um botão na Tela Bloqueada pularia isso. O toque abre o cartão.

### Para verificar num celular de verdade

Assinar a partir do app da Tela de Início, o comportamento depois de o celular dormir por horas, os modos de Foco e o
que acontece com a assinatura quando o app é removido e adicionado de novo. Nada disso se resolve só com a
documentação.

## Agora

| # | Proposta | Problema que resolve | Esforço | Risco |
|---|---|---|---|---|
| 1 | HTTPS pelo `tailscale serve`, opcional (`RC_PUBLIC_ORIGIN`) | Sem contexto seguro não há service worker, push nem API de área de transferência (veja acima) | M | Médio: muda a guarda de `Host`/`Origin` e obriga a parear de novo |
| 2 | Notificações push: permissão ou pergunta esperando, terminou, encerrou, travou | Você só descobre abrindo o app. Os eventos vêm do status que o daemon já deriva (`idle`, `busy`, `waiting`, `closed`), mais "ocupada sem evento novo no transcript há N minutos" para travada. Inclui o selo no ícone com o número de aprovações pendentes e ajustes por aparelho | G | Médio-alto: primeiro tráfego de saída para terceiros, segredos novos, alertas falsos de "travou" |
| 3 | O agente avisa o dono: `agent-remote notify "..."` pelo socket local e, melhor, uma ferramenta que a sessão chama, com uma caixa de entrada no app | O agente não consegue pedir atenção. Atenção: em sessão aberta pelo app o `Bash` sempre pergunta, então uma chamada de CLI abriria um cartão de aprovação a cada vez; uma ferramenta do mod ou um MCP pequeno evita isso. Não está confirmado se o `mod/rc-bridge` consegue registrar uma ferramenta nem se ele carrega sob `claude -p` | M | Médio: um canal novo para injeção de prompt, então limite de taxa e as regras de texto acima são obrigatórios |
| 4 | Testes, rodando no CI | Não há testes em `src/` e o CI não roda nenhum. A checagem de Host/Origin, a expiração do pareamento, as regras de recusa de envio ao painel, o filtro de caracteres de controle, o parser de uso e a validação de perfis ficam sem rede de segurança. Acrescentar um runner no front para `visible()` e o renderizador de markdown | M | Baixo |
| 5 | Uma unidade `systemd` de usuário e `agent-remote install-service` | O daemon não sobrevive a um reboot; o paliativo do README é uma sessão do `tmux` | P | Baixo |
| 6 | Chaves em inglês no formato do comando `usage` | O parser só aceita os literais em português `restam`, `pessoal`, `dia` e `semana` (`src/usage.rs`). Manter os atuais aceitos | P | Baixo |
| 7 | `agent-remote doctor` | A tabela de problemas lista uns 15 modos de falha. Um comando conferiria `tmux`, o IP do Tailscale, `XDG_RUNTIME_DIR`, `claude` no `PATH`, a pasta confiável, a porta, o socket e a ponte | P | Baixo |

## Depois

| # | Proposta | Problema que resolve | Esforço | Risco |
|---|---|---|---|---|
| 8 | Suporte a macOS | Só roda em Linux. O código lê `/proc` (`src/terminal.rs`, `src/takeover.rs`) e exige `XDG_RUNTIME_DIR` (`src/config.rs`, `src/launcher.rs`): precisa de equivalentes via `ps` ou `libproc`, um diretório de runtime alternativo e um agente `launchd` | G | Médio: nada foi testado no macOS |
| 9 | Matriz de suporte testada das outras CLIs | `codex`, `agy`, `opencode` e `hermes` são descobertas, mas não testadas. A guarda "recusar com um diálogo aberto" procura o texto do diálogo do Claude, então hoje é possível um envio às cegas no diálogo de aprovação de outra CLI | M | Médio-alto: cada CLI tem seus próprios prompts |
| 10 | Mais alvos de release | Uma tag já gera no CI o binário Linux x86_64 com SHA-256. Falta: arm64 e procedência assinada | P | Baixo-médio: cuidado de cadeia de suprimentos no job de release |
| 11 | Último acesso por aparelho e `revoke --all` | O app e `agent-remote devices` mostram só o nome e a data de pareamento, então é difícil achar um aparelho parado ou perdido | P | Baixo |
| 12 | Um webhook ou `ntfy` para os mesmos eventos | Quem não quer push da Apple ou do Google, ou não quer HTTPS, ainda quer o aviso. Uma URL configurável recebe o mesmo evento genérico | P | Médio: a URL é um segredo e valem as mesmas regras de texto |
| 13 | Entrada por voz no app, transcrita no computador | O ditado do teclado do iOS e do Android já funciona no campo de mensagem. Um botão de microfone gravaria com `MediaRecorder`, enviaria o áudio e transcreveria com o Whisper (`whisper.cpp`) no computador, então a voz não sai das suas máquinas e funciona igual em todo celular. O reconhecimento de voz do próprio navegador é o caminho mais barato, mas no Android passa pelo Google e no app da Tela de Início do iPhone é instável | M | Médio: envio de áudio, download do modelo e transcrição na GPU ou lenta na CPU |

## Talvez

| # | Proposta | Problema que resolve | Esforço | Risco |
|---|---|---|---|---|
| 14 | App nativo para iOS | O Web Push no iOS exige um app web da Tela de Início, e o README anota que ele guarda os dados separados do Safari. Custos: conta de desenvolvedor Apple, revisão da App Store, uma segunda base de código | G | Alto |
| 15 | Vários computadores num app só | Um celular, várias máquinas (`RC_NAME` existe), mas o token e a origem pertencem a um daemon | G | Médio-alto: um token por host no navegador |
| 16 | Navegar e retomar conversas antigas | O app lista só sessões abertas; os transcripts em `~/.claude/projects/` já são lidos para as abertas | M | Baixo-médio: conteúdo antigo exibido no celular |

## Fora do plano

- Botões Permitir ou Negar numa notificação, ou qualquer jeito de aprovar sem ver o pedido inteiro.
- Um modo que pule as permissões do agente.
- Tailscale Funnel ou qualquer exposição fora da tailnet.
- Comando, caminho, conteúdo de arquivo ou texto do modelo numa notificação.
