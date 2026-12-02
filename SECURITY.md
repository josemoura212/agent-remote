# Security

Report vulnerabilities privately through GitHub's **Security > Report a vulnerability** on the repository. Please do
not open a public issue with the details.

## Reporting a flaw

Say what an attacker needs to have (network position, a paired device, access to the local account) and what they
gain. The project is maintained on a best-effort basis, with no guaranteed response time.

Only the latest version of the main branch receives fixes.

## What counts as a flaw

- Any API action without a paired device, other than the public routes (the page, the app files, the icons and
  `/api/pair`).
- Bypassing the `Host` and `Origin` check, or the size, connection and time limits.
- Reading, writing or deleting a file outside what the app is meant to reach (uploads, profiles, the bridge).
- Leaking a token, a profile secret or a process's environment in the API, in logs or on a command line.
- The app approving or typing something the user did not see: a permission answered without them, text that lands in
  an open dialog, or request content truncated or hidden in the card.
- The app offering a mode that skips the agent's permissions.

## What the project protects

| Threat | Defense |
|---|---|
| Access from outside your network | the daemon only listens on a Tailscale IP (`100.64.0.0/10`) or loopback |
| Unauthorized device | single-use pairing link (5 minutes) and a per-device token, sent only in `Authorization: Bearer`; the server stores only the hash |
| Malicious website in the browser | `Host` and `Origin` check, token in a header (no cookie) and a CSP without inline code |
| Unauthenticated network peer tying up the daemon | at most 128 connections (32 per address; with HTTPS the cap is 128 in total), 10 s for the header and 30 s for the body |
| DNS rebinding or a cross-origin request | with HTTPS, `RC_PUBLIC_ORIGIN` adds one exact `Host` and `Origin`, compared in full: no wildcard, no suffix, every other name refused. The daemon then listens on loopback only |
| Wrong file passed off as an image | type checked by content, server-generated name, size and age (24 hours) limits |
| Approving without seeing | the permission card shows the whole request; control characters and text-direction characters are shown escaped |
| Text typed blindly into a pane | the app refuses to send while a request is open and re-checks the state before each step |
| Configuration read by another user on the machine | `~/.config/agent-remote/` with mode `0700`; pairing, upload and profile-environment files with `0600` |
| The daemon used to reach arbitrary hosts through push | the subscription endpoint must be HTTPS on a known Apple, Google or Mozilla push host |
| A revoked device staying connected | revoking drops the streams that are already open |

Sessions opened by the app run with rules that always ask for `Write`, `Edit`, `NotebookEdit` and `Bash`, and the app
only offers the always-ask and plan-only modes.

## What it does not protect against

- **A paired device has the same power as your user on the computer**: the app opens a terminal and types into it
  without asking for approval. Revoke a lost device with `agent-remote revoke <id>`.
- Another program of your user: it already reads the configuration and writes to the bridge queue, and any process
  that writes to `~/.config/agent-remote/inbox/<session>/` sends a prompt as if it were you.
- Whoever administers your Tailscale network and its ACLs.
- There is no TLS of its own: encryption is Tailscale's (WireGuard, or HTTPS from `tailscale serve` when you opt in).
  Do not expose the port outside it, and never use Tailscale Funnel: it publishes the service to the internet.
- With HTTPS, the machine name goes to the public Certificate Transparency log. Rename the machine first if the name
  is sensitive. The daemon trusts nothing but the proxy: it listens on loopback only, and it ignores forwarding
  headers because any local process could forge them.
- **Push is the first traffic to a third party.** It is off unless a device subscribes (and it needs HTTPS). The
  daemon then calls the push service of Apple, Google or Mozilla, and only those hosts over HTTPS: the endpoint comes
  from the browser, so any other host is refused. The payload is encrypted (RFC 8291) and fixed by kind, with no
  session name, folder, command or agent text. The one exception is a message a session sends with
  `agent-remote notify`, and only on a device that turned on "Show the message on the Lock Screen" (off by default):
  then it carries the session name (up to 60 characters) and the agent's text (up to 300), stripped of control and
  text-direction characters, and its size varies with that text. The vendor sees timing, size and the daemon-to-device link. The
  VAPID key and the subscriptions (capability URLs) are in `~/.config/agent-remote/` with mode `0600` and never in a
  log or an API response; a subscription belongs to one device and is deleted when it is revoked or the push service
  answers 404 or 410.
- Several peers on your tailnet together can still tie up the connections and make the app unavailable. With HTTPS
  every connection comes from `127.0.0.1`, so a single peer can do it alone, for as long as it keeps opening
  connections. The remedy is the tailnet ACL: only your own devices should reach the machine.
- Hostile content reaching an agent session (a file, a web page, a message from another agent) can try to push the
  model into asking for a permission. The card shows the whole request, but you are the one who decides.

## Dependencies

CI runs [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) (security advisories, licenses and dependency
sources) on every pull request and once a week, and `cargo build` uses `--locked`. The front end pins its versions in
`web/package-lock.json`.
