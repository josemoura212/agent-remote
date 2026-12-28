# AgentRemote

**English** · [Português](README.pt-BR.md)

Control the coding agent sessions running on your computer from your phone, over [Tailscale](https://tailscale.com).
Self-hosted: a single Rust daemon and a small web app, no third-party server. Linux only for now.

The app speaks English, Portuguese (pt-BR) and Spanish: it follows the phone and can be changed in Settings. Daemon
logs and the command line are in English.

Independent project, not affiliated with Anthropic or with the makers of the other CLIs.

> **Read before installing:** a paired device can run any command on your computer. See [Security](#security) and
> [SECURITY.md](SECURITY.md).

## Quick install

One command on Linux (x86_64). It downloads the latest release, checks its SHA-256, installs `agent-remote` in
`~/.local/bin` (no root) and runs `agent-remote setup`:

```bash
curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/josemoura212/agent-remote/main/install.sh | sh
```

`agent-remote setup` checks what you need: `tmux`, Tailscale installed and signed in, `XDG_RUNTIME_DIR`, Claude Code
installed and signed in, and a free port. For each missing item it explains why, shows the exact command and runs it
only if you answer yes (the default is no; without an interactive terminal it never runs anything). The default is
plain HTTP on your Tailscale address. It never uses Funnel. When everything is ready it offers a systemd user service,
starts the daemon and shows the pairing QR code.

If HTTPS is enabled on your tailnet, setup also offers it as an option. It first warns that the machine name goes into
the public Certificate Transparency log, then shows the exact command (`tailscale serve --bg <port>`, which needs
sudo) and runs it only if you answer yes. The daemon then starts with `RC_HOST=127.0.0.1` and `RC_PUBLIC_ORIGIN`. If
you decline, or the command fails, it keeps plain HTTP. The manual steps are in
[Optional: HTTPS through `tailscale serve`](#optional-https-through-tailscale-serve).

The checksum file comes from the same release as the archive: it catches a corrupted or cut download, not a
compromised release. To read the script first, download `install.sh`, read it and run `sh install.sh`. Add `--dry-run`
to see what it would do without changing anything. To only check your machine later, run `agent-remote setup --check`.

The manual steps are in [Installation](#installation).

## Contents

- [Quick install](#quick-install)
- [What it does](#what-it-does)
- [Requirements](#requirements)
- [Installation](#installation)
- [Usage](#usage)
- [Bridge for sessions that are already open](#bridge-for-sessions-that-are-already-open)
- [Profiles](#profiles)
- [Images](#images)
- [Voice](#voice)
- [Security](#security)
- [Architecture](#architecture)
- [Environment variables](#environment-variables)
- [Troubleshooting](#troubleshooting)

## What it does

- Lists open sessions, shows the conversation live, and sends messages and images
- Approves or denies the permission requests of sessions opened by the app
- Opens a new session, switches model and reasoning effort, and resumes a terminal session inside the app
- Opens a `tmux` terminal to run commands without an agent
- Shows usage limits

## Requirements

- Linux with `tmux`
- Tailscale installed and connected on the computer and on the phone
- [Claude Code](https://claude.com/claude-code) already installed and signed in
- To build: Rust 1.95 (`rust-toolchain.toml` makes `rustup` install the right version) and Node.js `^20.19` or
  `>=22.12` with `npm`
- `XDG_RUNTIME_DIR` set (any `systemd` user session already sets it)

## Installation

The manual way, building from source. The [quick install](#quick-install) does all of this for you.

1. Clone the repository and enter it.

2. Build the front end. The binary embeds the contents of `web/dist/`, so this step comes before Rust:

   ```bash
   npm --prefix web ci
   ```

   ```bash
   npm --prefix web run build
   ```

3. Build the daemon:

   ```bash
   cargo build --release --locked
   ```

4. Put the binary on your `PATH`. The app suggests `agent-remote init`, and the commands below assume it:

   ```bash
   install -Dm755 target/release/agent-remote ~/.local/bin/agent-remote
   ```

5. Start the daemon with this computer's Tailscale IP:

   ```bash
   RC_HOST=$(tailscale ip -4) agent-remote
   ```

   The daemon only accepts a Tailscale IP (`100.64.0.0/10`) or loopback. The default port is `3790` (`RC_PORT`).

   To survive closing the terminal (it does not survive a reboot):

   ```bash
   tmux -L rc new-session -d -s agent-remote-daemon "env RC_HOST=$(tailscale ip -4) agent-remote"
   ```

6. In another terminal, generate the pairing link:

   ```bash
   agent-remote pair
   ```

   The link is valid for 5 minutes and one use. In a terminal the command also prints its QR code. Open the link in
   your phone's browser; the phone must be on the same Tailscale network.

7. Optional: install the [bridge](#bridge-for-sessions-that-are-already-open) to control sessions that are already
   open in a terminal.

### Optional: HTTPS through `tailscale serve`

Plain HTTP on the Tailscale IP works, but the browser treats it as an insecure origin (no notifications, no clipboard
API). To get HTTPS, let Tailscale terminate TLS in front of the daemon:

1. In the Tailscale admin console, turn on MagicDNS and **Enable HTTPS**
   ([guide](https://tailscale.com/kb/1153/enabling-https)).
2. **Warning:** Tailscale publishes the names of machines that get a certificate in the public Certificate
   Transparency log. Rename the machine first if its name is sensitive.
3. Start the daemon on loopback with the public origin (your machine's MagicDNS name):

   ```bash
   RC_HOST=127.0.0.1 RC_PUBLIC_ORIGIN=https://<machine>.<tailnet>.ts.net agent-remote
   ```

4. Forward HTTPS to it, inside your tailnet only:

   ```bash
   tailscale serve --bg 3790
   ```

   **Never use `tailscale funnel`**: it exposes the app to the whole internet.
5. Pair again with `agent-remote pair`; it prints the HTTPS link. The token lives in the browser's storage, which
   belongs to one origin, so every device must pair again and any Home Screen app must be added again from the new
   address.

`RC_PUBLIC_ORIGIN` accepts only `https://` and a host name (no path, wildcard or IP), and requires `RC_HOST` to be
loopback. The plain `http://127.0.0.1:<RC_PORT>` address keeps working on the computer itself.

### Optional: push notifications

With HTTPS on, the app can notify you when a session waits for you, finishes, ends or looks stuck. It is off until a
device turns it on in the app, and it needs the app added to the Home Screen on iPhone and iPad (iOS 16.4 or later).

**This is the only time the daemon talks to a third party.** To deliver a notification it makes an outbound HTTPS call
to the push service of the phone's browser vendor (Apple, Google or Mozilla). The text is encrypted end to end, but
the vendor sees when a notification is sent, its size, and which computer talks to which device. The daemon only
sends to those three vendors' hosts, over HTTPS. If you filter outbound traffic, allow `*.push.apple.com`,
`fcm.googleapis.com` and `updates.push.services.mozilla.com`. The daemon also needs the system certificate store
(`ca-certificates`).

The notification carries only a fixed sentence by kind and the app's own route: never a session name, folder,
command, file or anything the agent wrote. There are no Allow or Deny buttons: a tap opens the app, where you see the
whole request. A device that used the app in the last few seconds is not notified, and bursts are merged. The
VAPID signing key (`vapid.key`) and the subscriptions (`push.json`) live in `~/.config/agent-remote/` with mode
`0600`. Revoking a device, or "disconnect this device", deletes its subscription.

A session can also send you a message of its own: ask the agent to run `agent-remote notify "<text>"` (for example
"notify me when the build finishes"). The command talks to the daemon through the local socket, so only your user can
send one. By default the notification says only "Message from the agent" and opens that session. The agent's text
and the session name reach the Lock Screen only on a device where you turn on "Show the message on the Lock Screen"
in Settings. The text is capped at 300 characters and stripped of control and text-direction characters. Messages
are never merged, and they have their own limit of 10 per hour per device, so they never use up the other notices.

## Usage

### Commands

| Command | Short | What it does |
|---|---|---|
| `agent-remote` | | starts the daemon (requires `RC_HOST`) |
| `agent-remote init [name]` | `i` | opens a `tmux` session in this terminal that is visible in the app |
| `agent-remote pair` | `p` | generates the pairing link (5 minutes, one use) and, in a terminal, its QR code |
| `agent-remote devices` | `d` | lists the devices |
| `agent-remote revoke <id>` | `r` | revokes a device and drops its open streams |
| `agent-remote setup [--check]` | | checks what is missing, offers to install it, then starts the daemon (`--check` only reports) |
| `agent-remote help` | | help |

`pair`, `devices` and `revoke` talk to the daemon through a local socket (`$XDG_RUNTIME_DIR/agent-remote.sock`,
mode `0600`): the daemon must be running.

### On iPhone

The QR code opens the link in Safari. An app added to the Home Screen keeps its data separate from Safari: to use it
there, copy the link and paste it into the app's own pairing screen.

In Settings, disconnecting this device revokes its token on the server. Without a connection to the server, nothing
is erased.

### Session types

| Origin | What the app does |
|---|---|
| Opened by the app | live conversation, messages, model, reasoning effort, ultracode, plan mode, and approval of `Write`, `Edit`, `NotebookEdit` and `Bash` |
| In the app's `tmux` | messages and keys, under the session's own permission rules |
| Terminal with the bridge (`mod/rc-bridge`) | conversation, sending and stopping; a request not read within 5 s is deleted |
| Terminal without the bridge | read-only |

The app lists only the panes of AgentRemote's own `tmux` socket (`rc`). A `tmux` you opened separately does not
appear. For terminal sessions, prompts waiting in Claude's queue show up as **Queued**.

**A session opened by the app** runs `claude -p` with permission rules that always ask for `Write`, `Edit`,
`NotebookEdit` and `Bash`, even if your own settings allow those tools. The app only offers the
always-ask and plan-only modes, never a mode that skips permissions. Up to 8 sessions can be open at once. It only runs in a folder that Claude already marked as trusted (open it once in the terminal): `-p`
mode skips the trust prompt.

**Approval card**: `Bash` shows the description and the command; `Write`, `Edit` and `NotebookEdit` show the file and
the content or the lines removed and added. The other fields are shown alongside, and the full JSON is collapsed.
Nothing is truncated. Control characters and text-direction characters are shown as `\u{…}`. You answer with
**Allow** or **Deny**.

**Ultracode** applies to the session only; its state is read from `claude` when the conversation opens and checked
again after a change. **Fast mode** is not in the app: `claude` accepts the setting, but Haiku, the only model used
in tests, does not support it, and reading the setting back only returns what was asked for.

**System blocks**: in the conversation, `<system-reminder>` and similar blocks become a note ("Hidden block: …");
commands, their output and task notices become one line, and a message from another agent shows its first line. This
only applies to a block that starts a line, outside a code fence.

**Resume in the app**: ends the terminal session with `SIGTERM` and resumes the same conversation in the app's
`tmux`, with the same arguments. It refuses a session that is working, waiting for an answer, or has no saved
conversation, and a command-line option the app does not know. The arguments are kept, including those that loosen
permissions. It also refuses a session that uses Bedrock, Vertex, Foundry, or its own key or token without a profile
that defines them.

### Sending to a pane

- With a permission request open (`waiting` status or a dialog on screen), the app refuses. A line containing
  `Do you want to proceed`, or starting with `❯ 1.`, in the last 15 lines of the screen counts as a dialog.
- The state is checked again before each step of the send. If the pane changed (Claude exited and it became a shell,
  for example), the send stops.
- In Claude, the text is pasted (bracketed paste). Only text starting with `/` or `!` is typed, because commands and
  `!` only work when typed.
- Claude or `node` without a session record: refused.
- Another CLI: the text is only pasted, on a single line, and only if the program accepts bracketed paste. Enter is
  pressed from the terminal screen.
- Shell: the text is typed and executed. Images are not sent to a shell.
- Control characters other than the line break: refused.
- Screen keys: `Enter`, `Escape`, arrows, `Tab`, `BTab`, `BSpace`, `C-c`, `C-d`, `C-j`, `C-r`, `C-l`, `C-u`, `Space`,
  `PPage`, `NPage`, `Home`, `End`, `1`, `2`, `3`, `y` and `n`.

### Usage limits

The Usage tab (`/api/usage`) shows real numbers only: the limits from `~/.claude/state/statusline-last.json` and the output of the
profiles' `usage` commands, cached for 60 seconds. The file is read every 5 seconds, and the last valid limit of each
window (5 hours and week) is kept in memory: a session that writes a null `rate_limits` does not erase it. It
disappears after 15 minutes without confirmation, when the window rolls over, or when the daemon restarts.

## Bridge for sessions that are already open

The `mod/rc-bridge` mod lets the app send messages to, and stop, a session that is already open in a regular terminal.
It requires a Claude Code version with mod support. Inside Claude:

```text
/plugin marketplace add /path/to/the/repository/mod
/plugin install rc-bridge@agent-remote
/reload-plugins
```

The bridge reads `~/.config/agent-remote/inbox/<session>/` once per second and marks the session as active in an
`alive` file. The daemon only offers sending to a session whose heartbeat is less than 5 seconds old.

**Any process of your user that writes to that folder sends a prompt as if it were you**, with or without the app.

## Profiles

`~/.config/agent-remote/profiles.json`, with an example in `profiles.example.json`. Read when the daemon starts.

| Field | Purpose |
|---|---|
| `id`, `label` | identification (`id` with `a-z`, `0-9`, `-` and `_`, up to 32 characters) |
| `type` | `claude` (conversation in the app) or `terminal` (opens a pane) |
| `command` | program and initial arguments |
| `env`, `envFiles` | variables; `envFiles` reads the secret from a file, so it never goes through the command line |
| `args` | extra arguments for `claude` sessions |
| `folders` | allowed folders (empty: any folder under the home directory) |
| `unset` | inherited variables to remove (default `CLAUDE*`, `ANTHROPIC*`) |
| `usage` | optional usage command, no shell |

Without a file, the app discovers the `codex`, `agy`, `opencode` and `hermes` CLIs on the `PATH`, and any
`~/.config/*/settings.json` with `env.ANTHROPIC_BASE_URL`, without running anything. No secret value appears in the API
or in logs. CLIs other than Claude have not been tested.

The `usage` command prints lines in one of these formats:

```text
<window>: remaining 40% reset=2026-01-01T00:00:00Z
personal enabled=true day=1.5/10 reset=<ISO> week=4/50 reset=<ISO>
```

(The keywords are literal. The parser accepts them in English (`remaining`, `personal`, `day`, `week`) and in
Portuguese (`restam`, `pessoal`, `dia`, `semana`).)

## Images

PNG, JPEG, GIF or WebP, up to 4 per message and 8 MB each. The app shrinks the image to 2048 px on its longest side and
converts it to JPEG on the device before sending. They are stored in `~/.config/agent-remote/uploads/` and deleted when
they are more than 24 hours old, on each upload or use of an image.

| Session | How the image arrives |
|---|---|
| Opened by the app | attached to the message |
| In the app's `tmux` | pasted path, which Claude turns into an attachment |
| Through the bridge | path in the text; Claude may ask permission to read it |

## Voice

The microphone button records up to 5 minutes, sends the audio to your computer and puts the transcribed text in the
message field, for you to review before sending. It needs HTTPS (browsers hide the microphone on plain HTTP) and a
transcriber, set in `RC_TRANSCRIBE`: the absolute path of a program that receives the recording path (MP4, WebM or Ogg)
as its only argument and prints the text.

[`contrib/transcribe-vibe.sh`](contrib/transcribe-vibe.sh) does it with [vibe](https://github.com/thewh1teagle/vibe) and
`ffmpeg`. Set `VOICE_LANGUAGE` (`pt`, `en`, `es`), because `auto` may guess wrong in short recordings. The recording is
deleted after the transcription. One recording is transcribed at a time.

## Security

Whoever has a paired device runs any command on this machine, through the terminal (`tmux`), **without approval**.
Authentication is `Authorization: Bearer` only. Revoke devices you do not use. Traffic is HTTP inside Tailscale, which
already encrypts the path; do not expose the port outside it.

- The daemon refuses any `RC_HOST` outside `100.64.0.0/10` and loopback.
- `Host` and `Origin` must be exactly `RC_HOST:RC_PORT` (plus `RC_PUBLIC_ORIGIN` when set, compared in full); the CSP
  allows no inline script or style.
- Limit of 128 connections (32 per address; with HTTPS every connection comes from the local proxy, so the cap is 128
  in total), 10 s for the header and 30 s for the body.
- `~/.config/agent-remote/` is created with mode `0700`; the server keeps only the hash of each device's token.

The full threat model and how to report a flaw are in [SECURITY.md](SECURITY.md).

## Architecture

```text
src/        Rust daemon (axum + hyper): src/http/ (routes and protections), src/session/ (claude -p sessions),
            tmux, bridge, profiles, pairing, uploads
web/        web app in React + TypeScript + Vite + Tailwind; the output of web/dist/ is embedded in the binary
mod/        rc-bridge marketplace and plugin (a Claude Code mod, in TypeScript)
```

`agent-remote` is a single process: it serves the app and the HTTP API, opens the local socket for the `pair`,
`devices` and `revoke` commands, reads Claude's session records in `~/.claude/sessions/` and transcripts in
`~/.claude/projects/`, and controls `tmux` through the `rc` socket.

## Environment variables

| Variable | Purpose |
|---|---|
| `RC_HOST` | required: Tailscale IP (`tailscale ip -4`) or loopback |
| `RC_PUBLIC_ORIGIN` | optional: `https://<machine>.<tailnet>.ts.net` when behind `tailscale serve`; requires `RC_HOST` on loopback |
| `RC_PORT` | daemon port (default `3790`) |
| `RC_NAME` | machine name shown in the app (default: `/etc/hostname`) |
| `RC_TMUX_SOCKET` | `tmux` socket (default `rc`) |
| `RC_TRANSCRIBE` | optional: absolute path of the program that turns a voice recording into text |
| `XDG_RUNTIME_DIR` | where the local socket and the temporary profile files live |

To test without disturbing a daemon that is already running, use your own `RC_TMUX_SOCKET`, `RC_PORT` and
`XDG_RUNTIME_DIR`.

## Troubleshooting

The messages below are quoted as the daemon prints them.

| Symptom | Cause and fix |
|---|---|
| `RC_HOST is required` | start with `RC_HOST=$(tailscale ip -4) agent-remote` |
| `RC_HOST must be a Tailscale IP (100.64.0.0/10) or loopback` | the address is outside that range; check with `tailscale ip -4` |
| `could not bind <address>` | the port is in use (another daemon?) or the IP is not this computer's; change `RC_PORT` |
| `the daemon is not running` | `pair`, `devices` and `revoke` need the daemon running, with the same `XDG_RUNTIME_DIR` |
| `XDG_RUNTIME_DIR is not set` | export the variable (for example `/run/user/$(id -u)`) |
| `Origin rejected` (403) | open exactly `http://<RC_HOST>:<RC_PORT>` (or the `RC_PUBLIC_ORIGIN`); any other name or IP is refused |
| `RC_PUBLIC_ORIGIN must ...` | it takes `https://<host name>` only, with no path, wildcard, IP or `:443`, and `RC_HOST` must be loopback |
| `Device not paired` (401) | token revoked or missing: generate a new link with `agent-remote pair` |
| `Link already used or expired` | the link is valid for 5 minutes and one use: generate another |
| `Claude does not trust this folder yet` | open Claude once in that folder in a terminal and accept the prompt |
| `Terminal or unknown session: read-only` | the session is not the app's and has no bridge; install `rc-bridge` or open it with `agent-remote init` |
| `The bridge for this session is not active` | the mod is not loaded in that session: `/reload-plugins` |
| `A request is open: answer it from the Screen view` | the session is waiting for a permission; answer on the Screen tab or on the computer |
| `The image expired: send it again` | images older than 24 hours are deleted |
| `Limit of 8 sessions opened by the app` | end a session opened by the app |
| `The folder must be inside your home directory` | the app only opens sessions and terminals under your `HOME` |
| `could not run tmux` | install `tmux` and check that it is on the daemon's `PATH` |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE).
