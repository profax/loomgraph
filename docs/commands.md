# Commands in detail

`loomgraph help <command>` lists the options of a command. This page explains
what the answers are made of.

## When the graph is built

`query`, `explain`, `path`, `impact`, and `view` don't need `build` first. They
use the graph of the nearest folder, the current one or one above it, that has a
graph or a `.git`. They build the graph when it's missing, when a file was added,
removed, or saved since, or when loomgraph itself changed. A file loomgraph
doesn't read, such as a log, counts only by its path, so a growing log doesn't
cause a new build.

Your home folder, or one above it, is never used this way, even under git: its
graph would take in everything outside a repository.

A build parses only the files whose text changed and links the whole project
again, so the graph is the same as one built from nothing. With 1,500 files, the
check takes about 0.1 seconds, a build from nothing about 2 seconds, and a build
after one file was saved about 0.5 seconds.

Everything is kept in `loomgraph-out/`, which has its own `.gitignore`, so git
leaves it alone:

| File | What it holds |
| --- | --- |
| `graph.json` | The graph |
| `graph.html` | The page that `view` writes |
| `parsed.jsonl` | What each file's parse gave, for the next build |
| `about.json` | A model's answers about your documents, from `link-docs` |

`--graph <file>` reads a graph as it is and builds nothing.

## Naming things

`explain`, `path`, and `impact` take a node in any of these forms:

- its name as in the code: `save`, `Store::save`
- a name qualified by its file or folder, the way code elsewhere writes it:
  `flags::parse`, `tax.Rate`
- a file's path: `src/store.rs`
- its full id: `src/store.rs::Store::save`

If a name fits several nodes, loomgraph lists them. If it fits none, loomgraph
lists close ones, if there are any.

## What a link rests on

Each call, read, or inheritance says how it was found, as `via`. From the most
certain to the least:

| `via` | The definition was found by |
| --- | --- |
| `type` | The type of the value it's called on |
| `path` | A written qualifier, as in `pkg.Run()` |
| `import` | A name the file imports |
| `file` | Being the only one by that name in the same file |
| `imported-file` | Being the only one in the files this file imports |
| `folder` | Being the only one in the same folder |
| `tree` | Being the only one in the whole project |

The graph is wrong most often with `tree`.

## query

`query` scores nodes by the words of your question. A word counts most in a name
and less in the comment just above a definition. From the best matches, it walks
two steps along the links (`--depth`).

After the code come up to three sections of your documents whose text has at
least half of the question's words, each with the line that answers best. That
text is read from the files, so a graph given with `--graph` has none.

The answer is cut to about 2,000 tokens (`--budget`). `--json` gives all of it.

A link that a model added is followed only from a section that matches the
question to its code. Otherwise the many sections about one file would crowd out
the code around it.

## explain

`explain` shows the node, the first sentence of its doc comment or Python
docstring, its code, and its links grouped by kind: called by, calls, contained
in, and so on. The code is read from the file, so a graph given with `--graph`
has none. Code that doesn't fit the budget is cut, and the answer names the lines
left out. If a group of links is too long, the rest is counted by file.

## path

`path` looks first for a chain of calls, reads, inheritance, and runs, however
long: that one file holds two functions says less than the calls between them.

If there is no such chain, `path` follows every kind of link in its own
direction, and may step from a definition up to its file. If that fails too, it
says so and shows the shortest path in any direction that doesn't go through a
hub, a node with more links than 99% of the graph and at least 50. It never goes
through a library from outside the project.

## impact

`impact` tells you what to look at before a change. It follows calls, reads,
inheritance, and runs back from the node: what uses it, what uses that, and so
on, each with the line of the use.

- Code up to three steps away (`--depth`) is named. The rest is counted by file.
- Tests that reach the node are listed separately, nearest first.
- So are the sections of your documents that mention it.
- A type or a file stands for everything in it. A file that imports it is named
  when nothing inside that file is.

`--json` gives all of it.

The answer doesn't include a use the graph couldn't resolve, or a type that code
only names, as in a signature. Before a change that breaks callers, search for
the name too.

## view

`view` writes the graph as one HTML file next to `graph.json`. The file opens
offline and loads nothing from the network. Nodes are colored by folder, and
linked ones sit close together. The least certain links, `folder` and `tree`, are
dashed.

Find a node by name, select it to list its links, or keep only it and its
neighbors. Filters hide kinds of links and nodes. The page follows your system's
light or dark theme, or keeps the one you pick.

## status

`status` shows the size of the graph, how many sections of your documents a model
linked, found to be about nothing in the project, or still has to answer, and the
first few files the last build didn't read. A file isn't read if it's over 1 MiB,
isn't UTF-8, has a path that isn't UTF-8, or sits in a folder that can't be
opened. `build` names all of them.

## link-docs

`link-docs` asks a model which files and definitions each section of your
documents is about, and adds those links to the graph. `explain` shows them as
"About, by a model" and "Described by, says a model".

**How it asks.** It runs Claude Code's own program, `claude`, signed in as you
are: with your Claude subscription, or with your API key if `ANTHROPIC_API_KEY`
is set. If the program has another name, put it in `LOOMGRAPH_CLAUDE`. Each call
runs in a new folder of its own with no tools, settings, hooks, or MCP servers, so
nothing written in a document can make the model act. On Linux and macOS, only
you can open that folder.

**What it asks.** Only sections with no answer yet, or whose answer names
something that is gone, up to 30 in a call. An unchanged section isn't asked
again. The model only picks among nodes that already exist, and each answer is
checked: every file must be in the project, and a name must fit exactly one node.
A wrong answer is dropped and asked again on the next run. A section's own
document never counts as what it's about.

**What it costs.** With 1,500 files and 162 sections, the first run took 7 calls
and 2.5 minutes: 371,000 tokens in, two thirds of them from the cache, and 33,000
out. `--dry-run` shows how much would be sent and asks nothing. `--calls` limits
the calls of one run, and `--model` picks the model (`haiku` by default).

**If something fails.** A call that fails, or an answer that can't be read, stops
the run with exit code 1 and says why. The answers before it are kept. If
`about.json` can't be read, or is a link rather than a file, the graph is built
without it and says so, and `link-docs` leaves the file as it is.

## mcp

`mcp` runs a Model Context Protocol server on stdin and stdout. It speaks the
2026-07-28 protocol and the handshake of the versions before it.

| Tool | What it does |
| --- | --- |
| `query`, `explain`, `path`, `impact` | The same as the commands |
| `sections_to_link` | Gives the next sections that wait for links, with the list of the project's files |
| `link_sections` | Takes the agent's answer and checks it, as `link-docs` does |

With the last two, an agent other than Claude Code can link your documents in its
own session.

A call reads the graph of the folder the agent runs in, or of the `project` it
names inside that folder, and builds the graph first if needed.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | The command ran |
| 1 | An error |
| 2 | Wrong arguments |
| 3 | A name fits several nodes, or both names given to `path` are one node |
| 4 | A name fits no node, or a question matches nothing |
| 5 | `path` found no path |
