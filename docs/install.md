# Installing Symweave

The usual steps are in the [README](../README.md#install). This page covers what
can go wrong, how to check a download, and how to build from source.

## Which archive to download

On macOS, Linux, and WSL, `uname -m` prints your processor: `x86_64` for Intel
and AMD, `aarch64` or `arm64` for Arm and Apple silicon.

## macOS says it can't verify Symweave

macOS doesn't start a program downloaded with a browser until Apple has checked
it, and Apple hasn't checked Symweave. If macOS says it can't verify
`symweave`, or the terminal prints only `killed`, remove the mark macOS put on
the file:

```
xattr -d com.apple.quarantine ~/.local/bin/symweave
```

## The terminal doesn't find Symweave

Add this line to `~/.zshrc` (zsh, the default on macOS) or `~/.bashrc` (bash),
then open a new terminal:

```
export PATH="$HOME/.local/bin:$PATH"
```

## Check the download

The `.sha256` file next to an archive holds its checksum. To check that the
archive was built from this repository by its release workflow, use the GitHub
CLI:

```
gh attestation verify symweave-*.tar.gz --repo profax/symweave
```

## Build from source

You need git, a C compiler, and Rust 1.100 or later. The build takes a few
minutes and puts the program in `~/.cargo/bin`:

```
cargo install --locked --git https://github.com/profax/symweave symweave
```

A program built from source doesn't update itself: run the command again.

## How updates work

Once a day, when an agent starts a session, a program from a release asks GitHub
for the latest release in the background. If there is a newer one, Symweave
checks the archive against its checksum, replaces the program, and brings the
plugins that `install` set up to the same version. It uses the system's `curl`
and `tar`.

- `symweave update` does the same right away and says how it went.
- `symweave status` says why the last check failed, if it did.
- `SYMWEAVE_NO_UPDATE=1` turns the daily check off.

Version 0.1.0 can't update itself: install a newer one by hand once.

## If you have loomgraph

Symweave was called loomgraph up to version 0.3. Versions 0.2 and 0.3 update
themselves to `symweave`, in the same folder, and connect it to the same agents.
To do it right away, run `loomgraph update`. If you got the Claude Code plugin
from GitHub, also run `symweave install`.

`loomgraph` still works after that: it runs `symweave`. Once nothing of yours
calls it, you can delete it. The archives named `loomgraph` in a release are only
for this update.
