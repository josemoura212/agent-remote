# Roadmap

**English** · [Português](ROADMAP.pt-BR.md)

What could come next for AgentRemote. These are proposals, not promises: the project is maintained on a best-effort
basis, and anything that touches authentication, `Host`/`Origin` checks or what the app types into a pane follows the
rules in [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).

Effort: **S** (days), **M** (about two weeks), **L** (a month or more). Risk is the risk of the change itself, to
security or to existing users.

- [Featured: notifications](#featured-notifications)
- [Now](#now)
- [Later](#later)
- [Maybe](#maybe)
- [Not planned](#not-planned)

## Featured: notifications

**Problem.** Today you only learn that a session wants a permission, asked a question, finished or got stuck by opening
the app. A phone remote that cannot call you back is a phone you have to keep watching.

**Goal.** Web Push in the web app for:

- a permission request or a question waiting for an answer;
- a session that finished its turn, ended on its own, or looks stuck;
- a message the Claude session itself sends to the owner, to get attention or to report something.

Three deliverables, in this order (items 1 to 3 below): HTTPS, the notifications, the agent-initiated message.

### What the documentation says

| Constraint | Source |
|---|---|
| iPhone and iPad: Web Push works only for a web app added to the Home Screen, from iOS/iPadOS 16.4, with a manifest whose `display` is `standalone` or `fullscreen`. A page open in a Safari tab cannot receive it. (The app's manifest is already `standalone`.) | [WebKit: Web Push for Web Apps on iOS and iPadOS](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/) |
| Asking for permission and subscribing must follow a user gesture, such as tapping a button. | [WebKit](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/), [WebKit: Meet Web Push](https://webkit.org/blog/12945/meet-web-push/) |
| `userVisibleOnly` is required and silent push is not supported: every push must show a notification, and breaking that promise gets the subscription revoked. | [WebKit: Meet Web Push](https://webkit.org/blog/12945/meet-web-push/) |
| Push needs an active service worker, and only a secure context can register one. HTTPS and loopback (`localhost`, `127.0.0.1`) are secure; plain HTTP on any other IP address, including a Tailscale IP, is not. | [MDN: Push API](https://developer.mozilla.org/en-US/docs/Web/API/Push_API), [MDN: Secure contexts](https://developer.mozilla.org/en-US/docs/Web/Security/Secure_Contexts) |
| The message goes through the push service of the browser's vendor, and the app cannot choose it. On iOS it is Apple's (allow `*.push.apple.com` if you filter outbound traffic); the web.dev example uses an endpoint on `fcm.googleapis.com`. So the daemon needs outbound internet access, and so does the phone. | [WebKit](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/), [web.dev: Push overview](https://web.dev/articles/push-notifications-overview) |
| The payload is encrypted end to end (RFC 8291, `aes128gcm`), so the push service cannot read it. It still sees timing, size, and which server talks to which subscription. | [RFC 8291](https://datatracker.ietf.org/doc/html/rfc8291), section 7 |
| The sender identifies itself with VAPID (RFC 8292): an ES256 JWT with an `exp` of at most 24 hours and an optional `sub` contact, which the push service can see. | [RFC 8292](https://datatracker.ietf.org/doc/html/rfc8292) |
| A `PushSubscription` endpoint is a capability URL: knowing it is enough to send to that app, so it must stay secret. | [MDN: Push API](https://developer.mozilla.org/en-US/docs/Web/API/Push_API) |
| A push service must accept at least 4096 bytes. `TTL` is required, `Urgency` is optional, and a `404` or `410` answer means the subscription is gone and must be deleted. | [web.dev: Web Push protocol](https://web.dev/articles/push-notifications-web-push-protocol) |
| Notifications appear on the Lock Screen, in Notification Center and on a paired Apple Watch. The app icon badge works for Home Screen web apps, but needs notification permission to show. | [WebKit](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/) |

Not checked against Apple's own developer documentation: newer Safari versions may also accept a declarative push
format. Treat it as something to evaluate later, not as a requirement.

### The path: HTTPS through Tailscale

Today the daemon speaks plain HTTP on the Tailscale IP, and `src/http/guard.rs` accepts only a `Host` equal to
`RC_HOST:RC_PORT` and an `Origin` equal to `http://RC_HOST:RC_PORT`. The browser treats that origin as insecure, so
there is no service worker and no push. The proposed path keeps the daemon as it is and puts Tailscale in front:

1. In the Tailscale admin console, turn on MagicDNS and **Enable HTTPS**
   ([Tailscale: enabling HTTPS](https://tailscale.com/kb/1153/enabling-https)).
2. Run `tailscale serve` on the computer. It terminates HTTPS with a certificate Tailscale provisions and forwards to a
   local HTTP server; the documentation says only `http://127.0.0.1` targets are supported
   ([Tailscale: Serve](https://tailscale.com/kb/1242/tailscale-serve)). The daemon would listen on loopback, which
   `RC_HOST` already allows.
3. Add one setting, for example `RC_PUBLIC_ORIGIN=https://<machine>.<tailnet>.ts.net`, so the guard accepts exactly
   that `Host` and `Origin` in addition to today's pair.

Things to know before choosing it:

- **Machine names become public.** Tailscale publishes the names of the machines that get certificates in the
  Certificate Transparency log, and warns against enabling HTTPS if a machine name is sensitive. Rename the machine
  first. Certificates last 90 days, and MagicDNS names stay reachable over plain HTTP.
- **Never use Tailscale Funnel.** Serve shares inside the tailnet; Funnel exposes the service to the whole internet.
- **A new origin means a new pairing.** The token lives in `localStorage`, which belongs to one origin, and a Home
  Screen app keeps its own data. Every device pairs again and the Home Screen app is added again from the new address.
- **The per-peer limit stops working as intended.** Behind `tailscale serve` every connection comes from `127.0.0.1`,
  so `MAX_PER_PEER` (32, in `src/server.rs`) becomes one shared cap for the whole tailnet. Limits would have to move
  to the device, after authentication.
- Plain HTTP on the IP can stay for people who do not want HTTPS. The app detects `window.isSecureContext` and hides
  notifications there.
- A bonus: the clipboard API also needs a secure context (`web/src/lib/clipboard.ts` works around it today).

Terminating TLS inside the daemon with `tailscale cert` files is possible, but adds a TLS dependency and renewal work
for no gain over `tailscale serve`.

### What changes in security

- **A first third party.** The README promises no third-party server. Push means the daemon makes outbound HTTPS calls
  to Apple's or Google's push service. It must be off by default, enabled by the owner, and documented as an exception.
- **Metadata leaves the machine.** The payload is encrypted, but timing, size and the daemon-to-subscription link are
  visible to the push service.
- **New secrets.** The VAPID private key and each subscription endpoint live in `~/.config/agent-remote/` with mode
  `0600`, never in a log or an API response. A subscription belongs to one device: `revoke` and "disconnect this
  device" delete it, and so does a `404` or `410` from the push service. The VAPID `sub` is a project URL, never a
  personal e-mail.
- **The guard keeps exact matching.** One configured HTTPS origin, compared in full. No wildcard, no suffix match, and
  every other `Host` is still refused (DNS rebinding).
- **The service worker does one thing.** It handles `push` and `notificationclick`, has no `fetch` handler and caches
  nothing, so no API response or token ends up in a cache. It is served from `/sw.js`, which the CSP (`script-src
  'self'`) already allows.
- **Safari forbids silent push, so the daemon decides, not the worker.** The worker must show every push it gets. To
  avoid notifying someone who is already looking at the app, the daemon skips a device that polled in the last few
  seconds.
- **Abuse limits.** Rate limit and deduplicate per session and per kind; a burst of pending approvals becomes one
  notification with a count that replaces the previous one.

### What must not go in the notification text

The text travels through Apple or Google and sits on the Lock Screen and the Watch. It is fixed text chosen by kind, in
the app's language:

- "A session is waiting for you", "A session finished", "A session looks stuck", "Message from a session".
- At most an opaque target to open (the app's own route). The details load after the tap, behind the token.

Never in the text, the title or the payload: the command, its arguments, a file path, file content or diff, the session
name, the folder or repository, anything the model wrote, an error or tool output, a pairing link or code, a token, the
machine name. Anything the agent writes (item 3) is untrusted, like the transcript: it stays inside the app unless the
owner turns on "show agent text on the Lock Screen", which is off by default, capped in length and filtered with the same
control-character and text-direction rules as the approval card.

**No Allow or Deny buttons on the notification.** The card shows the whole request so you never approve unseen
([SECURITY.md](SECURITY.md)); a button on the Lock Screen would skip it. A tap opens the card.

### To verify on a real phone

Subscribing from the Home Screen app, the behaviour after the phone sleeps for hours, Focus modes, and what happens to
the subscription after the app is removed and added again. None of this can be settled from the documentation.

## Now

| # | Proposal | Problem it solves | Effort | Risk |
|---|---|---|---|---|
| 1 | HTTPS through `tailscale serve`, opt-in (`RC_PUBLIC_ORIGIN`) | No secure context, so no service worker, push or clipboard API (see above) | M | Medium: changes the `Host`/`Origin` guard and forces re-pairing |
| 2 | Push notifications: permission or question waiting, finished, ended, stuck | You only find out by opening the app. Events come from the status the daemon already derives (`idle`, `busy`, `waiting`, `closed`), plus "busy with no new transcript event for N minutes" for stuck. Includes the icon badge with the number of pending approvals and per-device toggles | L | Medium-high: first outbound third-party traffic, new secrets, false "stuck" alerts |
| 3 | The agent notifies the owner: `agent-remote notify "..."` through the local socket and, better, a tool the session can call, with an in-app inbox | The agent cannot ask for attention. Note: in sessions opened by the app, `Bash` always asks, so a CLI call would raise an approval card each time; a mod tool or a small MCP server avoids that. Whether `mod/rc-bridge` can register a tool, and whether it loads under `claude -p`, is not confirmed | M | Medium: a new channel for prompt injection, so rate limits and the text rules above are mandatory |
| 4 | Tests, run in CI | There are no tests in `src/` and CI runs none. The Host/Origin check, pairing expiry, the pane-send refusal rules, the control-character filter, the usage parser and profile validation have no regression net. Add a front-end runner for `visible()` and the markdown renderer | M | Low |
| 5 | A `systemd` user unit and `agent-remote install-service` | The daemon does not survive a reboot; the README's workaround is a `tmux` session | S | Low |
| 6 | English keys for the `usage` command format | The parser only accepts the Portuguese literals `restam`, `pessoal`, `dia` and `semana` (`src/usage.rs`). Keep them accepted | S | Low |
| 7 | `agent-remote doctor` | The troubleshooting table lists about 15 failure modes. One command would check `tmux`, the Tailscale IP, `XDG_RUNTIME_DIR`, `claude` on the `PATH`, the trusted folder, the port, the socket and the bridge | S | Low |

## Later

| # | Proposal | Problem it solves | Effort | Risk |
|---|---|---|---|---|
| 8 | macOS support | Linux only. The code reads `/proc` (`src/terminal.rs`, `src/takeover.rs`) and needs `XDG_RUNTIME_DIR` (`src/config.rs`, `src/launcher.rs`): it needs equivalents through `ps` or `libproc`, a runtime-directory fallback and a `launchd` agent | L | Medium: nothing has been tried on macOS |
| 9 | A tested support matrix for the other CLIs | `codex`, `agy`, `opencode` and `hermes` are discovered but untested. The "refuse while a dialog is open" guard looks for Claude's dialog text, so a blind send into another CLI's approval dialog is possible today | M | Medium-high: each CLI has its own prompts |
| 10 | More release targets | A tag already builds a Linux x86_64 binary with its SHA-256 in CI. Missing: arm64 and signed provenance | S | Low-medium: supply-chain care for the release job |
| 11 | Last-seen per device and `revoke --all` | The app and `agent-remote devices` show only a name and the pairing date, so a stale or lost device is hard to spot | S | Low |
| 12 | A webhook or `ntfy` sink for the same events | People who do not want Apple or Google push, or do not want HTTPS, still want the alert. A configurable URL receives the same generic event | S | Medium: the URL is a secret and the same text rules apply |
| 13 | Voice input in the app, transcribed on the computer | The keyboard dictation of iOS and Android already works in the message field. A mic button would record with `MediaRecorder`, upload the audio and transcribe it with Whisper (`whisper.cpp`) on the computer, so the voice never leaves your machines and works the same on every phone. The browser's own speech recognition is the cheaper path, but on Android it goes through Google and on an iPhone Home Screen app it is unreliable | M | Medium: audio uploads, a model download and a GPU or slow CPU transcription |

## Maybe

| # | Proposal | Problem it solves | Effort | Risk |
|---|---|---|---|---|
| 14 | A native iOS app | Web Push on iOS needs a Home Screen web app, and the README notes it keeps its data apart from Safari. Costs: an Apple developer account, App Store review, a second codebase | L | High |
| 15 | Several computers in one app | One phone, many machines (`RC_NAME` exists), but a token and an origin belong to one daemon | L | Medium-high: one token per host in the browser |
| 16 | Browse and resume past conversations | The app lists open sessions only; the transcripts in `~/.claude/projects/` are already read for open ones | M | Low-medium: old content shown on the phone |

## Not planned

- Allow or Deny buttons on a notification, or any way to approve without seeing the whole request.
- A mode that skips the agent's permissions.
- Tailscale Funnel or any exposure outside the tailnet.
- Command, path, file content or model text in a notification.
