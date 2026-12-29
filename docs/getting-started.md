---
title: Getting started
description: Install Kitrun from crates.io, source or a release archive. Check for updates and initialise Kitrun. Preview a first session or point Kitrun at skills and profiles in your dotfiles.
---

# Getting started

Kitrun starts a harness already installed on your machine. Put its executable on your `PATH`. Install Git for worktree detection and the `sqlite3` command for Codex and OpenCode history.

## Install from crates.io

Install the package with a current stable Rust toolchain:

```sh
cargo install --locked --registry crates-io kitrun
kitrun --version
```

Cargo puts the executable in `~/.cargo/bin` by default. Add that directory to your `PATH`.

## Install from source

Clone the repository using an account with access. Install mise, then run:

```sh
git clone https://github.com/instinct-1/kitrun-cli.git
cd kitrun-cli
mise install rust
mise exec -- cargo install --locked --path .
kitrun --version
```

## Install a release

Download an archive and `SHA256SUMS` from [GitHub Releases](https://github.com/instinct-1/kitrun-cli/releases). You need access to the repository to download a private release. Check your machine with `uname -sm`.

| Machine | Archive suffix |
| --- | --- |
| macOS, Apple silicon | `aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `x86_64-apple-darwin.tar.gz` |
| Linux, ARM64 | `aarch64-unknown-linux-musl.tar.gz` |
| Linux, x86-64 | `x86_64-unknown-linux-musl.tar.gz` |

For example, in the directory containing the Apple silicon archive and checksum file:

```sh
archive=kitrun-v0.1.0-aarch64-apple-darwin.tar.gz
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c -
tar -xzf "$archive"
mkdir -p ~/.local/bin
install -m 755 kitrun ~/.local/bin/kitrun
```

On Linux, use `sha256sum -c -` in the checksum pipeline. Add `~/.local/bin` to your `PATH` if needed, then run `kitrun --version`.

## Update Kitrun

Kitrun 0.2.0 adds `kitrun update`. If you have the 0.1.0 archive, install 0.2.0 first. Run `kitrun update` to check crates.io immediately. If a newer stable version exists, Kitrun installs it at the active executable's location. This works before init and requires curl, Cargo, a Rust toolchain and permission to write to the installation directory. Archive users can also download a new archive.

Before an interactive harness launch, Kitrun checks at most once per day. Type `y` to install the offered version for the next invocation. Press Enter or wait five seconds to skip and continue. An offline registry does not prevent the harness from starting.

Dry runs, redirected streams, CI and recognized agent sessions skip automatic checks. Set `KITRUN_NO_UPDATE_CHECK=1` in other automation, including agents that allocate a terminal. The explicit command still works.

## Initialise and preview

```sh
kitrun init
kitrun codex --dry-run
kitrun codex
```

Init creates `~/.config/kitrun/settings.jsonc`, a personal skills directory and a profiles directory. It prints the native configuration locations it finds. An existing settings file is preserved. You can substitute `claude`, `kimi`, `grok` or `opencode` for `codex`.

## Bring an existing setup

Set `skillsDir` and `profilesDir` to your own directories. Relative paths resolve from the settings file. Export any variable used in a path before running Kitrun.

```jsonc "~/.config/kitrun/settings.jsonc"
{
  "skillsDir": "$DOTFILES/ai/shared/skills",
  "profilesDir": "$DOTFILES/ai/kitrun-profiles"
}
```

Start with a single profile. Compare a bare preview with a selected preview before adding it to your harness defaults. Move provider settings from a shell alias into a [target](targets.md). Native sign-in and permission prompts remain part of the installed harness.
