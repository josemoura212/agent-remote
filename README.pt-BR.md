# AgentRemote

[English](README.md) · **Português**

Controle pelo celular as sessões do Claude Code e de outros agentes de terminal que rodam no seu computador, pelo
[Tailscale](https://tailscale.com). Auto-hospedado: um daemon em Rust e um app web pequeno, sem servidor de terceiros.
Por enquanto, só Linux. Tudo fica na sua máquina e só é acessível pela sua rede do Tailscale.

O app fala inglês, português (pt-BR) e espanhol: segue o idioma do celular e pode ser trocado em Ajustes. Os logs
do daemon e a linha de comando são em inglês.

Projeto independente, sem vínculo com a Anthropic nem com os fabricantes das outras CLIs.

> **Leia antes de instalar:** um aparelho pareado executa qualquer comando no seu computador. Veja
> [Segurança](#segurança) e [SECURITY.md](SECURITY.md).

## Instalação rápida

Um comando, no Linux (x86_64). Ele baixa a última release, confere o SHA-256, instala o `agent-remote` em
`~/.local/bin` (sem root) e roda `agent-remote setup`:

```bash
curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/josemoura212/agent-remote/main/install.sh | sh
```

O `agent-remote setup` confere o que você precisa: `tmux`, Tailscale instalado e logado, `XDG_RUNTIME_DIR`, Claude Code
instalado e logado e uma porta livre. Para cada item que falta, explica o motivo, mostra o comando exato e só o roda se
você responder sim (o padrão é não; sem terminal interativo ele nunca roda nada). O padrão é HTTP simples no seu
endereço do Tailscale. Ele nunca usa Funnel. Com tudo pronto, oferece um serviço de usuário do systemd, sobe o daemon e
mostra o QR de pareamento.

Se o HTTPS estiver ligado na sua tailnet, o setup também o oferece como opção. Antes, avisa que o nome da máquina vai
para o registro público do Certificate Transparency, depois mostra o comando exato (`tailscale serve --bg <porta>`,
que precisa de sudo) e só o roda se você responder sim. O daemon então sobe com `RC_HOST=127.0.0.1` e
`RC_PUBLIC_ORIGIN`. Se você recusar, ou o comando falhar, ele mantém o HTTP simples. Os passos manuais estão em
[Opcional: HTTPS com `tailscale serve`](#opcional-https-com-tailscale-serve).

O arquivo de soma vem da mesma release que o pacote: ele pega um download corrompido ou cortado, não uma release
comprometida. Para ler o script antes, baixe o `install.sh`, leia e rode `sh install.sh`. Com `--dry-run` ele mostra o
que faria sem mudar nada. Para só conferir a máquina depois, rode `agent-remote setup --check`.

Os passos manuais estão em [Instalação](#instalação).

## Sumário

- [Instalação rápida](#instalação-rápida)
- [O que faz](#o-que-faz)
- [Requisitos](#requisitos)
- [Instalação](#instalação)
- [Uso](#uso)
- [Ponte para sessões já abertas](#ponte-para-sessões-já-abertas)
- [Perfis](#perfis)
- [Imagens](#imagens)
- [Voz](#voz)
- [Segurança](#segurança)
- [Arquitetura](#arquitetura)
- [Variáveis de ambiente](#variáveis-de-ambiente)
- [Solução de problemas](#solução-de-problemas)

## O que faz

- Lista as sessões abertas, mostra a conversa ao vivo e envia mensagem e imagem
- Aprova ou nega os pedidos de permissão das sessões abertas pelo app
- Abre sessão nova, troca modelo e raciocínio, retoma no app uma sessão do terminal
- Abre um terminal `tmux` para rodar comandos sem agente
- Mostra os limites de uso

## Requisitos

- Linux com `tmux`
- Tailscale instalado e conectado no computador e no celular
- [Claude Code](https://claude.com/claude-code) já instalado e autenticado
- Para compilar: Rust 1.95 (o `rust-toolchain.toml` instala a versão certa pelo `rustup`) e Node.js
  `^20.19` ou `>=22.12` com `npm`
- `XDG_RUNTIME_DIR` definido (qualquer sessão de usuário com `systemd` já define)

## Instalação

O jeito manual, compilando do código-fonte. A [instalação rápida](#instalação-rápida) faz tudo isto por você.

1. Clone o repositório e entre nele.

2. Compile o front. O binário embute o resultado de `web/dist/`, então este passo vem antes do Rust:

   ```bash
   npm --prefix web ci
   ```

   ```bash
   npm --prefix web run build
   ```

3. Compile o daemon:

   ```bash
   cargo build --release --locked
   ```

4. Deixe o binário no `PATH`. O app sugere `agent-remote init` e os comandos abaixo supõem isso:

   ```bash
   install -Dm755 target/release/agent-remote ~/.local/bin/agent-remote
   ```

5. Suba o daemon com o IP do Tailscale deste computador:

   ```bash
   RC_HOST=$(tailscale ip -4) agent-remote
   ```

   O daemon só aceita IP do Tailscale (`100.64.0.0/10`) ou loopback. A porta padrão é `3790` (`RC_PORT`).

   Para sobreviver ao fechamento do terminal (não sobrevive a reboot):

   ```bash
   tmux -L rc new-session -d -s agent-remote-daemon "env RC_HOST=$(tailscale ip -4) agent-remote"
   ```

6. Em outro terminal, gere o link de pareamento:

   ```bash
   agent-remote pair
   ```

   O link vale 5 minutos e um uso. Num terminal, o comando mostra também o QR. Abra o link no navegador do celular,
   que precisa estar na mesma rede do Tailscale.

7. Opcional: instale a [ponte](#ponte-para-sessões-já-abertas) para controlar sessões já abertas no terminal.

### Opcional: HTTPS com `tailscale serve`

O HTTP puro no IP do Tailscale funciona, mas o navegador o trata como origem insegura (sem notificações e sem a API
de área de transferência). Para ter HTTPS, deixe o Tailscale terminar o TLS na frente do daemon:

1. No painel de administração do Tailscale, ligue o MagicDNS e **Enable HTTPS**
   ([guia](https://tailscale.com/kb/1153/enabling-https)).
2. **Aviso:** o Tailscale publica no log público de Certificate Transparency o nome das máquinas que recebem
   certificado. Renomeie a máquina antes se o nome for sensível.
3. Suba o daemon no loopback com a origem pública (o nome MagicDNS da máquina):

   ```bash
   RC_HOST=127.0.0.1 RC_PUBLIC_ORIGIN=https://<maquina>.<tailnet>.ts.net agent-remote
   ```

4. Encaminhe o HTTPS para ele, só dentro da tailnet:

   ```bash
   tailscale serve --bg 3790
   ```

   **Nunca use `tailscale funnel`**: ele expõe o app para a internet inteira.
5. Pareie de novo com `agent-remote pair`; ele imprime o link HTTPS. O token fica no armazenamento do navegador, que
   pertence a uma única origem: todo aparelho precisa parear de novo e o app da Tela de Início precisa ser adicionado
   de novo a partir do endereço novo.

`RC_PUBLIC_ORIGIN` aceita só `https://` e um nome de host (sem caminho, curinga ou IP) e exige `RC_HOST` no loopback.
O endereço `http://127.0.0.1:<RC_PORT>` continua funcionando no próprio computador.

### Opcional: notificações push

Com o HTTPS ligado, o app pode avisar quando uma sessão espera por você, termina, acaba ou parece travada. Fica
desligado até um aparelho ativar no app, e no iPhone e iPad exige o app na Tela de Início (iOS 16.4 ou superior).

**Esta é a única vez em que o daemon fala com um terceiro.** Para entregar a notificação, ele faz uma chamada HTTPS de
saída ao serviço de push do fabricante do navegador do celular (Apple, Google ou Mozilla). O texto vai criptografado
de ponta a ponta, mas o fabricante vê quando a notificação é enviada, o tamanho dela e qual computador fala com qual
aparelho. O daemon só envia para os hosts desses três, por HTTPS. Se você filtra tráfego de saída, libere
`*.push.apple.com`, `fcm.googleapis.com` e `updates.push.services.mozilla.com`. O daemon também precisa do
repositório de certificados do sistema (`ca-certificates`).

A notificação leva só uma frase fixa por tipo e a rota do próprio app: nunca nome de sessão, pasta, comando, arquivo
nem nada que o agente escreveu. Não há botões Permitir ou Negar: o toque abre o app, onde você vê o pedido inteiro.
Um aparelho que usou o app nos últimos segundos não é notificado, e rajadas são fundidas. A chave de assinatura
VAPID (`vapid.key`) e as assinaturas (`push.json`) ficam em `~/.config/agent-remote/` com modo `0600`. Revogar um
aparelho, ou "desconectar este aparelho", apaga a assinatura dele.

Uma sessão também pode te mandar um recado: peça ao agente para rodar `agent-remote notify "<texto>"` (por exemplo,
"me avisa quando o build terminar"). O comando fala com o daemon pelo socket local, então só o seu usuário consegue
enviar. Por padrão o aviso diz só "Mensagem do agente" e abre aquela sessão. O texto do agente e o nome da sessão só
chegam à tela de bloqueio num aparelho em que você liga "Mostrar o recado na tela de bloqueio" nos Ajustes. O texto
vai até 300 caracteres, sem caracteres de controle nem de direção de texto. Recados nunca são fundidos, mas contam
num limite próprio de 10 por hora por aparelho, então nunca esgotam os outros avisos.

## Uso

### Comandos

| Comando | Atalho | O que faz |
|---|---|---|
| `agent-remote` | | sobe o daemon (exige `RC_HOST`) |
| `agent-remote init [nome]` | `i` | abre neste terminal uma sessão `tmux` visível no app |
| `agent-remote pair` | `p` | gera o link de pareamento (5 minutos, um uso) e, num terminal, o QR dele |
| `agent-remote devices` | `d` | lista os aparelhos |
| `agent-remote revoke <id>` | `r` | revoga um aparelho e derruba os streams abertos dele |
| `agent-remote setup [--check]` | | confere o que falta, oferece instalar e sobe o daemon (`--check` só relata) |
| `agent-remote help` | | ajuda |

Os comandos `pair`, `devices` e `revoke` falam com o daemon por um socket local (`$XDG_RUNTIME_DIR/agent-remote.sock`,
permissão `0600`): o daemon precisa estar no ar.

### No iPhone

O QR abre o link no Safari. O app adicionado à tela de início guarda os dados à parte do Safari: para usar por ele,
copie o link e cole na tela de pareamento do próprio app.

Em Settings, desconectar este aparelho revoga o token dele no servidor. Sem conexão com o servidor, nada é apagado.

### Tipos de sessão

| Origem | O que o app faz |
|---|---|
| Aberta pelo app | conversa ao vivo, mensagem, modelo, raciocínio, ultracode, plano e aprovação de `Write`, `Edit`, `NotebookEdit` e `Bash` |
| No `tmux` do app | mensagem e teclas, com as regras de permissão da própria sessão |
| Terminal com a ponte (`mod/rc-bridge`) | conversa, envio e parada; o pedido não lido em 5 s é apagado |
| Terminal sem ponte | só leitura |

O app lista só os painéis do socket `tmux` do próprio AgentRemote (`rc`). Um `tmux` aberto à parte não aparece. Nas sessões de terminal, os pedidos que esperam na fila do Claude aparecem
como **Queued**.

**Sessão aberta pelo app** roda `claude -p` com regras de permissão que perguntam sempre para `Write`, `Edit`,
`NotebookEdit` e `Bash`, mesmo que as suas configurações liberem essas ferramentas. O app oferece só os modos
"sempre perguntar" e "só planejar", nunca um modo que pule permissões. São até 8 sessões abertas ao mesmo tempo. Só
roda em pasta que o Claude já marcou como confiável (abra uma vez no terminal): o modo `-p` pula o aviso de confiança.

**Cartão de aprovação**: `Bash` mostra a descrição e o comando; `Write`, `Edit` e `NotebookEdit` mostram o arquivo e o
conteúdo ou as linhas que saem e entram. Os demais campos aparecem junto, e o JSON completo fica recolhido. Nada é
cortado. Caracteres de controle e de direção de texto aparecem como `\u{…}`. Você responde com
**Allow** ou **Deny**.

**Ultracode** vale só para a sessão; o estado é lido do `claude` ao abrir a conversa e conferido ao trocar.
**Modo rápido** não está no app: o `claude` aceita o ajuste, mas o Haiku, único modelo usado nos testes, não o suporta,
e a releitura do ajuste só devolve o que foi pedido.

**Blocos de sistema**: na conversa, `<system-reminder>` e afins viram uma nota ("Hidden block: …"); comando, saída e
aviso de tarefa viram uma linha, e o recado de outro agente mostra a primeira linha. Só vale para bloco que começa uma
linha, fora de cerca de código.

**Retomar no app**: encerra a sessão do terminal com `SIGTERM` e retoma a mesma conversa no `tmux` do app, com os
mesmos argumentos. Recusa sessão trabalhando, esperando resposta ou sem conversa gravada, e opção de linha de
comando que o app não conhece. Os argumentos são mantidos, inclusive os que soltam permissões. Recusa também a sessão
que usa Bedrock, Vertex, Foundry, chave ou token próprios sem perfil que os defina.

### Envio para um painel

- Com pedido de permissão aberto (status `waiting` ou diálogo na tela), o app recusa. Vale como diálogo uma linha
  `Do you want to proceed` ou começando por `❯ 1.` nas últimas 15 linhas da tela.
- O estado é conferido de novo antes de cada passo do envio. Se o painel mudou (o Claude saiu e virou um shell, por
  exemplo), o envio para.
- No Claude, o texto vai colado (bracketed paste). Só texto que começa por `/` ou `!` é digitado, porque comando
  e `!` só funcionam digitados.
- Claude ou `node` sem registro de sessão: recusa.
- Outra CLI: o texto é só colado, em uma linha, e só se o programa aceita colagem marcada. O Enter é pela tela do
  terminal.
- Shell: o texto é digitado e executado. Imagem não vai para um shell.
- Caracteres de controle além da quebra de linha: recusa.
- Teclas da tela: `Enter`, `Escape`, setas, `Tab`, `BTab`, `BSpace`, `C-c`, `C-d`, `C-j`, `C-r`, `C-l`, `C-u`,
  `Space`, `PPage`, `NPage`, `Home`, `End`, `1`, `2`, `3`, `y` e `n`.

### Limites de uso

A aba Usage (`/api/usage`) mostra só números reais: os limites de `~/.claude/state/statusline-last.json` e a saída dos comandos
`usage` dos perfis, em cache por 60 segundos. O arquivo é lido a cada 5 segundos, e o último limite válido de cada
janela (5 horas e semana) fica em memória: uma sessão que grava `rate_limits` nulo não o apaga. Ele some após
15 minutos sem confirmação, quando a janela vira ou quando o daemon reinicia.

## Ponte para sessões já abertas

O mod `mod/rc-bridge` deixa o app enviar mensagem e parar uma sessão que já está aberta num terminal comum. Exige um
Claude Code com suporte a mods. Dentro do Claude:

```text
/plugin marketplace add /caminho/do/repositorio/mod
/plugin install rc-bridge@agent-remote
/reload-plugins
```

A ponte lê `~/.config/agent-remote/inbox/<sessão>/` uma vez por segundo e marca a sessão como ativa num arquivo
`alive`. O daemon só oferece o envio a uma sessão com sinal de vida de menos de 5 segundos.

**Qualquer processo do seu usuário que escreva nessa pasta envia um prompt como se fosse você**, com ou sem o app.

## Perfis

`~/.config/agent-remote/profiles.json`, com exemplo em `profiles.example.json`. Lido na subida do daemon.

| Campo | Para quê |
|---|---|
| `id`, `label` | identificação (`id` com `a-z`, `0-9`, `-` e `_`, até 32 caracteres) |
| `type` | `claude` (conversa no app) ou `terminal` (abre um painel) |
| `command` | programa e argumentos iniciais |
| `env`, `envFiles` | variáveis; `envFiles` lê o segredo de um arquivo, sem ele passar pela linha de comando |
| `args` | argumentos extras das sessões `claude` |
| `folders` | pastas permitidas (vazio: qualquer pasta do home) |
| `unset` | variáveis herdadas a remover (padrão `CLAUDE*`, `ANTHROPIC*`) |
| `usage` | comando opcional de uso, sem shell |

Sem arquivo, o app descobre as CLIs `codex`, `agy`, `opencode` e `hermes` no `PATH` e os
`~/.config/*/settings.json` com `env.ANTHROPIC_BASE_URL`, sem executar nada. Nenhum valor de segredo sai na API ou
no log. As CLIs que não são o Claude não foram testadas.

O comando de `usage` imprime linhas em um destes formatos:

```text
<janela>: restam 40% reset=2026-01-01T00:00:00Z
pessoal enabled=true dia=1.5/10 reset=<ISO> semana=4/50 reset=<ISO>
```

As palavras são literais. O leitor as aceita em português (`restam`, `pessoal`, `dia`, `semana`) e em inglês
(`remaining`, `personal`, `day`, `week`).

## Imagens

PNG, JPEG, GIF ou WebP, até 4 por mensagem e 8 MB cada. O app reduz a imagem para 2048 px no maior lado e a converte em
JPEG no aparelho antes de enviar. Ficam em `~/.config/agent-remote/uploads/` e são apagadas quando têm mais de 24 horas,
a cada envio ou uso de imagem.

| Sessão | Como a imagem chega |
|---|---|
| Aberta pelo app | anexada à mensagem |
| No `tmux` do app | caminho colado, que o Claude transforma em anexo |
| Pela ponte | caminho no texto; o Claude pode pedir permissão para ler |

## Voz

O botão de microfone grava até 5 minutos, envia o áudio ao seu computador e coloca o texto transcrito no campo de
mensagem, para você conferir antes de enviar. Precisa de HTTPS (o navegador esconde o microfone em HTTP) e de um
transcritor, definido em `RC_TRANSCRIBE`: o caminho absoluto de um programa que recebe o caminho da gravação (MP4, WebM
ou Ogg) como único argumento e imprime o texto.

O [`contrib/transcribe-vibe.sh`](contrib/transcribe-vibe.sh) faz isso com o [vibe](https://github.com/thewh1teagle/vibe) e o
`ffmpeg`. Defina `VOICE_LANGUAGE` (`pt`, `en`, `es`), porque o `auto` pode errar o idioma em gravação curta. A gravação é
apagada depois da transcrição. Uma gravação é transcrita por vez.

## Segurança

Quem tem um aparelho pareado executa qualquer comando nesta máquina, pelo terminal (`tmux`), **sem pedir aprovação**.
A autenticação é só por `Authorization: Bearer`. Revogue o que não usa. O tráfego é HTTP dentro do Tailscale, que já
cifra o caminho; não exponha a porta fora dele.

- O daemon recusa qualquer `RC_HOST` fora de `100.64.0.0/10` e do loopback.
- `Host` e `Origin` precisam ser exatamente `RC_HOST:RC_PORT` (mais `RC_PUBLIC_ORIGIN`, quando definida, comparada por
  inteiro); a CSP não permite script nem estilo inline.
- Limite de 128 conexões (32 por endereço; com HTTPS toda conexão vem do proxy local, então o teto é 128 no total),
  10 s para o cabeçalho e 30 s para o corpo.
- `~/.config/agent-remote/` é criada com permissão `0700`; o servidor guarda só o hash do token de cada aparelho.

O modelo de ameaça completo e como relatar uma falha estão em [SECURITY.md](SECURITY.md) (em inglês).

## Arquitetura

```text
src/        daemon em Rust (axum + hyper): src/http/ (rotas e proteções), src/session/ (sessões do claude -p),
            tmux, ponte, perfis, pareamento, uploads
web/        app web em React + TypeScript + Vite + Tailwind; o resultado de web/dist/ é embutido no binário
mod/        marketplace e plugin rc-bridge (mod do Claude Code, em TypeScript)
```

`agent-remote` é um processo só: serve o app e a API HTTP, abre o socket local dos comandos `pair`, `devices` e
`revoke`, lê os registros de sessão do Claude em `~/.claude/sessions/` e os transcritos em `~/.claude/projects/`, e
controla o `tmux` pelo socket `rc`.

## Variáveis de ambiente

| Variável | Para quê |
|---|---|
| `RC_HOST` | obrigatória: IP do Tailscale (`tailscale ip -4`) ou loopback |
| `RC_PUBLIC_ORIGIN` | opcional: `https://<maquina>.<tailnet>.ts.net` atrás do `tailscale serve`; exige `RC_HOST` no loopback |
| `RC_PORT` | porta do daemon (padrão `3790`) |
| `RC_NAME` | nome da máquina mostrado no app (padrão: `/etc/hostname`) |
| `RC_TMUX_SOCKET` | socket `tmux` (padrão `rc`) |
| `RC_TRANSCRIBE` | opcional: caminho absoluto do programa que transforma a gravação de voz em texto |
| `XDG_RUNTIME_DIR` | onde ficam o socket local e os arquivos temporários de perfil |

Para testar sem mexer num daemon que já roda, use `RC_TMUX_SOCKET`, `RC_PORT` e `XDG_RUNTIME_DIR` próprios.

## Solução de problemas

As mensagens abaixo aparecem como o daemon as imprime (em inglês).

| Sintoma | Causa e saída |
|---|---|
| `RC_HOST is required` | suba com `RC_HOST=$(tailscale ip -4) agent-remote` |
| `RC_HOST must be a Tailscale IP (100.64.0.0/10) or loopback` | o endereço está fora dessa faixa; confira com `tailscale ip -4` |
| `could not bind <endereço>` | a porta está em uso (outro daemon?) ou o IP não é deste computador; troque `RC_PORT` |
| `the daemon is not running` | `pair`, `devices` e `revoke` precisam do daemon no ar, com o mesmo `XDG_RUNTIME_DIR` |
| `XDG_RUNTIME_DIR is not set` | exporte a variável (por exemplo `/run/user/$(id -u)`) |
| `Origin rejected` (403) | abra exatamente `http://<RC_HOST>:<RC_PORT>` (ou a `RC_PUBLIC_ORIGIN`); qualquer outro nome ou IP é recusado |
| `RC_PUBLIC_ORIGIN must ...` | ela aceita só `https://<nome de host>`, sem caminho, curinga, IP nem `:443`, e `RC_HOST` precisa ser loopback |
| `Device not paired` (401) | token revogado ou ausente: gere um link novo com `agent-remote pair` |
| `Link already used or expired` | o link vale 5 minutos e um uso: gere outro |
| `Claude does not trust this folder yet` | abra o Claude uma vez nessa pasta no terminal e aceite o aviso |
| `Terminal or unknown session: read-only` | a sessão não é do app e não tem ponte; instale o `rc-bridge` ou abra com `agent-remote init` |
| `The bridge for this session is not active` | o mod não está carregado nessa sessão: `/reload-plugins` |
| `A request is open: answer it from the Screen view` | a sessão espera uma permissão; responda pela aba Screen ou no computador |
| `The image expired: send it again` | imagens com mais de 24 horas são apagadas |
| `Limit of 8 sessions opened by the app` | encerre uma sessão aberta pelo app |
| `The folder must be inside your home directory` | o app só abre sessão e terminal dentro do seu `HOME` |
| `could not run tmux` | instale o `tmux` e confira se está no `PATH` do daemon |

## Contribuir

Veja [CONTRIBUTING.md](CONTRIBUTING.md) (em inglês: código, comentários e commits do projeto são em inglês).

## Licença

[MIT](LICENSE).
