<div align="center">

**English** | [Русский](README.ru.md)

<img src="docs/readme/header.en.png" alt="Symweave. A map of your code that coding agents can ask">

</div>

A map of your codebase that coding agents can ask instead of reading file after
file: what calls this function, how two parts connect, what a change would
break.

[![CI](https://github.com/profax/symweave/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/profax/symweave/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/profax/symweave)](https://github.com/profax/symweave/releases)

One command shows a function, its code, what it calls, and what calls it. Here
it is in [cobra](https://github.com/spf13/cobra), shortened:

```
$ symweave explain legacyArgs
NODE args.go::legacyArgs (function, L28)

Code:
28  func legacyArgs(cmd *Command, args []string) error {
29      // no subcommand, always take args
30      if !cmd.HasSubCommands() {
31          return nil
32      }
    …
39  }

Calls (4):
  --> command.go::Command::CommandPath (method, L1465) at args.go:36 (via type)
  --> command.go::Command::HasParent (method, L1677) at args.go:35 (via type)
  …

Called by (1):
  <-- command.go::Command::Find (method, L757) at command.go:776 (via folder)
```

## Features

- **Answers with a file and a line.** Functions, methods, types, constants, and
  document headings, with the calls, imports, and inheritance between them.
- **See what a change would touch.** `impact` follows the callers step by step
  and lists the tests that reach the code and the documents that mention it.
- **No guessing.** A call is linked only when exactly one definition fits. The
  links are [checked against compilers](#accuracy) on nine projects.
- **Code and documents together.** Markdown headings are part of the graph,
  linked to the files and functions they mention.
- **Always up to date.** The graph is rebuilt when your files change. With 1,500
  files, the first build takes about 2 seconds, and an update about half a
  second.
- **The same every time.** The graph comes from parsing, not from a model, so
  the same files give the same graph. A model can add links from your documents
  to the code, but only if you ask for it.
- **Works with your agent.** Claude Code, Antigravity, Codex, Gemini CLI, and
  Cursor, all set up with one command.

## Install

1. Download the `symweave` archive for your computer from the
   [latest release](https://github.com/profax/symweave/releases/latest):

   | System | Processor | Archive name ends with |
   | --- | --- | --- |
   | macOS | Apple silicon | `aarch64-apple-darwin.tar.gz` |
   | macOS | Intel | `x86_64-apple-darwin.tar.gz` |
   | Linux, WSL | Intel or AMD | `x86_64-unknown-linux-musl.tar.gz` |
   | Linux, WSL | Arm | `aarch64-unknown-linux-musl.tar.gz` |
   | Windows | Intel or AMD | `x86_64-pc-windows-msvc.zip` |

2. Put the program in a folder on your `PATH`. On macOS, Linux, and WSL, run
   this in the folder with the archive:

   ```
   tar -xzf symweave-*.tar.gz
   mkdir -p ~/.local/bin
   mv symweave-*/symweave ~/.local/bin/
   ```

   On Windows, right-click the archive, choose **Extract All**, move
   `symweave.exe` to a folder such as `C:\Users\you\bin`, and add that folder
   to `Path` in **Edit environment variables for your account**.

3. Open a new terminal and connect Symweave to your agents:

   ```
   symweave install
   ```

Something didn't work, or you'd rather build from source? See
[Installing Symweave](docs/install.md).

## First steps

Start your agent in a git repository and ask about the code as usual. Claude
Code and Antigravity are told about the graph when a session starts; the other
agents see it in their list of tools.

You can ask the graph yourself, too. Run this anywhere in the repository; the
graph builds itself:

```
symweave query "how are orders saved"
```

Use the names from your code when you know them: `OrderClient` finds more than
"the client for orders".

## Commands

| Command | What it does |
| --- | --- |
| `symweave query "<question>"` | Finds the code and documents a question is about |
| `symweave explain <name>` | Shows a definition, its code, and everything linked to it |
| `symweave path <a> <b>` | Shows how two parts of the code connect |
| `symweave impact <name>` | Shows what a change would touch, including tests and documents |
| `symweave view` | Writes the graph as a web page you can browse offline |
| `symweave status` | Shows what's in the graph and which files weren't read |
| `symweave link-docs` | Asks a model which code each section of your documents is about |
| `symweave build [folder]` | Builds the graph of a folder, in git or not |
| `symweave mcp` | Runs the MCP server that agents connect to |
| `symweave install`, `uninstall` | Connects Symweave to your agents, or disconnects it |
| `symweave update` | Updates Symweave now |

[Commands in detail](docs/commands.md) covers the options, the exit codes, and
how answers are put together. [Agents](docs/agents.md) explains what `install`
sets up for each one.

## Languages

- **Code:** Rust, Go, TypeScript, JavaScript, Python, Java, Kotlin, Scala,
  Groovy, C, C++, Objective-C, C#, Swift, Dart, PHP, Ruby, Lua, Elixir, Zig,
  Bash, and PowerShell
- **Web and data:** Astro, CSS, and SQL
- **Configuration:** Nix, Terraform, `package.json` scripts, and GitHub Actions
  workflows
- **Documents:** Markdown

[What the graph holds](docs/graph.md) explains what is read in each language and
when a call is linked.

## Accuracy

Each project is indexed with tools built on its language's compiler or type
checker, and the calls in the graph are compared with that index. Precision is
the share of the graph's calls that the index confirms. Recall is the share of
the index's calls that the graph finds.

| Project | Language | Precision | Recall |
| --- | --- | --- | --- |
| Symweave | Rust | 99.9% | 95.6% |
| [ripgrep](https://github.com/BurntSushi/ripgrep) | Rust | 99.8% | 84.9% |
| [cobra](https://github.com/spf13/cobra) | Go | 99.9% | 99.5% |
| [ky](https://github.com/sindresorhus/ky) | TypeScript | 100.0% | 100.0% |
| [click](https://github.com/pallets/click) | Python | 98.1% | 94.0% |
| [ws](https://github.com/websockets/ws) | JavaScript | 95.9% | 94.3% |
| [postgresql-dart](https://github.com/isoos/postgresql-dart) | Dart | 91.1% | 93.4% |
| [picnic](https://github.com/JakeWharton/picnic) | Kotlin | 100.0% | 98.2% |
| [swift-argument-parser](https://github.com/apple/swift-argument-parser) | Swift | 99.0% | 96.6% |

The graph can miss a call, so before a change that breaks callers, search for
the name as well. [How accuracy is measured](docs/accuracy.md) has the rest of
the numbers and the command to run it yourself.

## Privacy

Symweave runs on your computer and doesn't collect usage data. It goes online
only for two things:

- **Updates.** It asks GitHub for the latest release once a day. Nothing about
  you or your code is sent.
- **`link-docs`, only when you run it.** It sends sections of your Markdown
  documents and the list of your project's files to Claude through your own
  Claude Code. Your code files aren't sent.

Your agent does send the answers it gets to its own model, just as it does with
the files it reads. [SECURITY.md](SECURITY.md) lists everything Symweave reads
and writes.

## Updates

A program from a release updates itself: once a day, when an agent starts a
session, it downloads a newer release if there is one and checks it against its
checksum. To turn that off, set `SYMWEAVE_NO_UPDATE=1`. You can always update
by hand with `symweave update`.

## Contributing

Bug reports and pull requests are welcome: start with
[CONTRIBUTING.md](CONTRIBUTING.md). Found a vulnerability? Please report it
privately, as described in [SECURITY.md](SECURITY.md).

## Credits

Symweave follows the design of
[Graphify](https://github.com/Graphify-Labs/graphify) by Safi Shamsi and the
Graphify contributors. Code carried over from it keeps its notice; see
[NOTICE](NOTICE).

## License

[Apache-2.0](LICENSE)

Starting with 0.4.0, each archive also carries the licenses of the libraries
built into the program, in `THIRD-PARTY-LICENSES.txt` and
`COPYRIGHT-library.html`.
