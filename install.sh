#!/bin/sh
# AgentRemote installer: downloads the latest release, checks its SHA-256, installs it in ~/.local/bin
# without root and runs `agent-remote setup`.
#
#   curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/josemoura212/agent-remote/main/install.sh | sh
#
# Options: --dry-run (only show what would happen), --version <tag>, --no-setup, --help.
#
# The whole script lives inside main(), called on the last line: a download cut short never runs half of it.

main() {
    set -eu

    repo="josemoura212/agent-remote"
    target="x86_64-unknown-linux-gnu"
    bin_dir="${HOME:-}/.local/bin"
    dry_run=0
    run_setup=1
    tag=""
    tmp=""
    staged=""

    say() {
        printf '%s\n' "$*"
    }

    die() {
        printf 'error: %s\n' "$*" >&2
        exit 1
    }

    usage() {
        say "Usage: install.sh [--dry-run] [--version <tag>] [--no-setup]"
        say ""
        say "  --dry-run        only show what would be done (it still asks GitHub which release is the latest)"
        say "  --version <tag>  install this release (for example v0.1.0) instead of the latest"
        say "  --no-setup       install only; do not run 'agent-remote setup'"
    }

    cleanup() {
        if [ -n "$staged" ]; then
            rm -f "$staged"
        fi
        if [ -n "$tmp" ]; then
            rm -rf "$tmp"
        fi
    }

    fetch() {
        curl --proto '=https' --tlsv1.2 -fsSL "$@"
    }

    sha256_of() {
        if command -v sha256sum >/dev/null 2>&1; then
            sha256sum "$1" | cut -d ' ' -f 1
        elif command -v shasum >/dev/null 2>&1; then
            shasum -a 256 "$1" | cut -d ' ' -f 1
        else
            die "sha256sum (or shasum) is required to check the download"
        fi
    }

    check_tag() {
        case "$1" in
            "" | *[!A-Za-z0-9._-]*) die "unexpected release tag: '$1'" ;;
            v[0-9]*) ;;
            *) die "unexpected release tag: '$1'" ;;
        esac
    }

    while [ "$#" -gt 0 ]; do
        case "$1" in
            --dry-run) dry_run=1 ;;
            --no-setup) run_setup=0 ;;
            --version)
                [ "$#" -ge 2 ] || die "--version needs a tag, for example --version v0.1.0"
                tag="$2"
                shift
                ;;
            -h | --help)
                usage
                return 0
                ;;
            *) die "unknown option: $1 (see --help)" ;;
        esac
        shift
    done

    [ -n "${HOME:-}" ] || die "HOME is not set"
    [ "$(id -u)" -ne 0 ] || die "do not run this as root: it installs in your own ~/.local/bin and needs no root"
    [ "$(uname -s)" = "Linux" ] || die "AgentRemote runs on Linux only for now"
    case "$(uname -m)" in
        x86_64 | amd64) ;;
        *) die "there is no prebuilt binary for $(uname -m); build from source (see the README)" ;;
    esac
    command -v curl >/dev/null 2>&1 || die "curl is required"
    command -v tar >/dev/null 2>&1 || die "tar is required"

    if [ -z "$tag" ]; then
        # The latest release redirects to /releases/tag/<tag>: no JSON to parse and no API rate limit.
        url=$(fetch -o /dev/null -w '%{url_effective}' "https://github.com/${repo}/releases/latest") ||
            die "could not reach GitHub to find the latest release"
        tag="${url##*/}"
    fi
    check_tag "$tag"

    name="agent-remote-${tag}-${target}"
    archive="${name}.tar.gz"
    sums="${archive}.sha256"
    base="https://github.com/${repo}/releases/download/${tag}"
    dest="${bin_dir}/agent-remote"

    case ":${PATH}:" in
        *":${bin_dir}:"*) on_path=1 ;;
        *) on_path=0 ;;
    esac

    if [ "$dry_run" -eq 1 ]; then
        say "Dry run: nothing is downloaded, written or run."
        say "  release:  ${tag}"
        say "  download: ${base}/${archive}"
        say "  download: ${base}/${sums}"
        say "  check:    the SHA-256 of the archive against ${sums} (a mismatch aborts, nothing is installed)"
        say "  install:  ${dest} (mode 755, replaced atomically)"
        if [ "$on_path" -eq 0 ]; then
            say "  note:     ${bin_dir} is not on your PATH; you would be told how to add it"
        fi
        if [ "$run_setup" -eq 1 ]; then
            say "  then:     ${dest} setup (asks before it changes anything)"
        fi
        return 0
    fi

    tmp=$(mktemp -d) || die "could not create a temporary directory"
    trap cleanup EXIT
    trap 'exit 1' HUP INT TERM

    say "Downloading AgentRemote ${tag}"
    fetch -o "${tmp}/${archive}" "${base}/${archive}" || die "could not download ${base}/${archive}"
    fetch -o "${tmp}/${sums}" "${base}/${sums}" || die "could not download ${base}/${sums}"

    expected=""
    read -r expected _ <"${tmp}/${sums}" || true
    expected=$(printf '%s' "$expected" | tr 'A-F' 'a-f')
    case "$expected" in
        "" | *[!0-9a-f]*) die "the checksum file is not a SHA-256 list" ;;
    esac
    [ "${#expected}" -eq 64 ] || die "the checksum file is not a SHA-256 list"
    actual=$(sha256_of "${tmp}/${archive}")
    if [ "$actual" != "$expected" ]; then
        die "SHA-256 mismatch for ${archive} (expected ${expected}, got ${actual}): nothing was installed"
    fi
    say "SHA-256 ok"

    tar -xzf "${tmp}/${archive}" -C "$tmp" "${name}/agent-remote" || die "the archive does not contain ${name}/agent-remote"
    [ -f "${tmp}/${name}/agent-remote" ] || die "the archive does not contain ${name}/agent-remote"

    mkdir -p "$bin_dir"
    staged="${bin_dir}/.agent-remote.new.$$"
    cp "${tmp}/${name}/agent-remote" "$staged"
    chmod 755 "$staged"
    # mv replaces the file in place: copying over a running daemon would fail with "Text file busy".
    mv -f "$staged" "$dest"
    staged=""
    say "Installed ${dest}"

    if [ "$on_path" -eq 0 ]; then
        say ""
        say "${bin_dir} is not on your PATH. Add this line to your shell profile (for example ~/.profile or ~/.bashrc):"
        say "    export PATH=\"\$HOME/.local/bin:\$PATH\""
    fi

    if [ "$run_setup" -eq 0 ]; then
        say "Run '${dest} setup' when you are ready."
        return 0
    fi

    say ""
    # Piped from curl, stdin is this script: setup needs the terminal for its questions.
    if [ -t 0 ]; then
        "$dest" setup || die "installed, but setup is incomplete: fix what it listed and run 'agent-remote setup' again"
    elif (exec </dev/tty) 2>/dev/null; then
        "$dest" setup </dev/tty || die "installed, but setup is incomplete: fix what it listed and run 'agent-remote setup' again"
    else
        say "No terminal to ask questions on. Run '${dest} setup' yourself."
    fi
}

main "$@"
