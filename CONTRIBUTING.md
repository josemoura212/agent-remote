# Contributing

1. Open an issue before large changes.
2. Work on a branch and open a pull request.
3. Do not report security flaws in a public issue: see [SECURITY.md](SECURITY.md).

The project language is English: code, identifiers, comments, commit messages, documentation, and the app's and the
daemon's user-facing strings. The Portuguese guide lives in [README.pt-BR.md](README.pt-BR.md) and must keep the same
content as [README.md](README.md).

## Environment

- Linux with `tmux`, Rust 1.95 (`rust-toolchain.toml` installs it through `rustup`) and Node.js `^20.19` or `>=22.12`.
- The binary embeds `web/dist/`, so the front end is built before Rust.

```bash
npm --prefix web ci
```

```bash
npm --prefix web run build
```

```bash
cargo build --release --locked
```

## Before sending

These steps run in CI and must pass:

```bash
npm --prefix web run build
```

```bash
cargo fmt --check
```

```bash
cargo clippy --all-targets --locked -- -D warnings
```

CI also runs [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) (`advisories`, `licenses` and `sources`, with the
configuration in `deny.toml`) on every pull request and once a week. To run it on your machine, with `cargo-deny`
installed:

```bash
cargo deny check advisories licenses sources
```

A new dependency in `Cargo.toml` or `web/package.json` comes with an updated `Cargo.lock` or `package-lock.json`, and
with its license allowed in `deny.toml`.

## Where things live

| Folder | What is in it |
|---|---|
| `src/` | Rust daemon; `src/http/` has the routes and protections, `src/session/` the `claude -p` sessions |
| `web/` | web app in React + TypeScript + Vite + Tailwind; the build produces `web/dist/` |
| `mod/` | `rc-bridge` marketplace and plugin, in TypeScript |

## Code rules

- Warnings are errors. `unwrap`, `expect`, `panic!`, indexing and unchecked arithmetic are denied in `Cargo.toml`.
- No `#[allow]` in the code.
- Write comments in English, and only when deleting one would make someone reintroduce a bug.
- The front end respects the server's CSP (`script-src 'self'`, `style-src 'self'`): no inline script or style and no
  resource from another origin. `vite.config.ts` emits fixed file names (`app.js`, `app.css`) because the server
  embeds the files by name.
- Never add a mode that skips permissions in the app: the agent's permission request must always reach the approval
  card, untruncated.
- A secret never goes to a log, an API response or a command line. Profile values live in a `0600` file.
- A change that touches authentication, `Host`/`Origin` checks, a file path coming from the phone, or what the app
  types into a pane must explain in the pull request what an unpaired device or a program of the same user can (or can
  no longer) do.

## Commits and pull requests

Commit messages in English, following [Conventional Commits](https://www.conventionalcommits.org/), with lines of up
to 100 characters. In the pull request, say what changed, why, and how you checked it. If the change was not tested on
a real phone, say so.
