# Changelog

Notable changes, newest first.

## 0.4.1 (2026-12-09)

- Windows: `install` gives the agents the program's path without the `\\?\`
  prefix, which `cmd` doesn't run, so Antigravity is told about the graph when a
  session starts.
- Windows: the copy of the old program that an update from loomgraph leaves
  behind goes with the next update.

## 0.4.0 (2026-12-09)

- loomgraph is now Symweave, and the command is `symweave`: another code graph
  for agents already had the old name. Version 0.2 or 0.3 updates itself to
  `symweave`, which it puts in the same folder, and connects the same agents to
  it; `loomgraph` stays and runs `symweave`. A project's `loomgraph-out` becomes
  `symweave-out`, with a model's answers in it. `LOOMGRAPH_NO_UPDATE` and
  `LOOMGRAPH_CLAUDE` still work beside `SYMWEAVE_NO_UPDATE` and
  `SYMWEAVE_CLAUDE`. If you got the Claude Code plugin from GitHub, run
  `symweave install` once.
- Go: a constant or variable read by its bare name is linked, anywhere in its
  package, unless a local of that name hides it. A `var ( … )` block and every
  name of `const a, b = 1, 2` have nodes.
- `_` in a document is no longer linked to a Go or Rust `_` declaration.
- Each archive carries the licenses of the libraries built into the program, in
  `THIRD-PARTY-LICENSES.txt` and `COPYRIGHT-library.html`.

## 0.3.0 (2026-12-08)

- `loomgraph impact <node>`, also an MCP tool: what a change to a function,
  type, constant or file would touch. The code that uses it, step by step
  with the line of each use, the tests that reach it and the documents that
  name it.
- `explain` shows the code of a function, type or constant, read from its
  file, with line numbers. Code too long for the budget is cut, and the
  answer says where the rest is.

## 0.2.0 (2026-12-08)

- loomgraph updates itself: once a day, when an agent starts a session, and
  at once with `loomgraph update`. `LOOMGRAPH_NO_UPDATE=1` turns the daily
  check off. Version 0.1.0 can't, so install this one by hand.
- `path` gives the chain of calls between two functions, however long, before
  a shorter way through the files that hold them.
- `query` also searches the text under the headings of the documents and
  shows up to three sections, each with the line that answers best.
- A file with no extension, such as `bin/tool`, is read in the language its
  `#!` line names.
- `explain` shows the first sentence of a definition's doc comment or
  docstring.
- serde_json is updated past a bug that let deeply nested JSON crash the
  program.

## 0.1.0 (2026-12-07)

The first release, with builds for macOS, Linux and Windows.


- `loomgraph build`: the graph of a folder from tree-sitter parsing, for
  the languages the README lists, and of Markdown documents:
  their headings (a front matter `title` when there is no `#` heading),
  their links and the files and definitions their code
  spans name.
- `loomgraph query`: the part of the graph that answers a question.
- `query`, `explain`, `path` and `view` build the graph of the repository
  they run in, and build it again when its files or loomgraph change.
- A build parses again only the files whose text changed since the last
  build and gives the same graph as a build from nothing. A file it does
  not read counts only by its path, so one that grows rebuilds nothing.
- A file over 1 MiB, not in UTF-8 or with a path that is not, and a folder
  that can't be opened are left out of the build rather than failing it:
  `build` names them; `query`, `explain`, `path` and `view`, when they
  build the graph, the MCP answer and the plugin's hooks say how many. `build <folder>` fails on a folder that does not exist.
- A file nested thousands of levels deep, as a generated chain of 20,000
  calls is, takes about a second to read and keeps every link.
- Nothing is read or written through a link in `loomgraph-out/`, and a
  file there past its limit, 512 MiB for the graph and the parse cache,
  64 MiB for the model's answers, is refused unread.
- `loomgraph explain`: a node and every edge it has, grouped by kind.
- Each call, read and inheritance says what it rests on, `via`, from the
  value's type down to the one definition by that name in the tree.
- `loomgraph path`: the shortest chain of edges between two nodes.
- Exit status 3 when a name fits several nodes, 4 when a name fits none or
  a question matches nothing, 5 when `path` finds no path.
- `loomgraph mcp`: `query`, `explain` and `path` as tools of an MCP server
  on stdin and stdout. A call's `project` is the folder the server started
  in or a folder inside it.
- A Claude Code plugin: a skill for when to ask the graph, hooks that tell
  Claude about it and bring it up to date when a session starts, and one
  that reminds Claude of it the first time a session or a subagent searches
  the code or opens a source file.
- `loomgraph install` and `uninstall`: the plugin for Claude Code, the MCP
  server, a plugin of its own and leave to call the graph's tools for
  Antigravity, and the MCP server for
  Codex, Gemini CLI and Cursor, for every agent found. `install` says when
  `PATH` won't lead Claude Code's plugin to this program; Antigravity's
  skill and hook call the MCP server and this program by its full path, so
  they need nothing on `PATH`. Both say when no
  agent was found, and `uninstall` reports what stayed. An agent's settings
  are written beside the file and renamed over it, so a crash leaves them
  whole, and a file behind a link stays a link.
- `loomgraph link-docs`: asks a model, through Claude Code as the user is
  signed in, which files and definitions each section of the documents is
  about, checks the answer and adds `about` edges; a section is asked again
  only when its text changes or a file or definition it was linked to is
  gone. Each call runs in a new folder of its own, which on Linux and macOS
  only the user can open. A call that
  fails stops the run with exit status 1 and says why; the answers before
  it are kept. Two runs at once keep each other's answers. Answers that
  can't be read are never written over: the build goes on without them and
  says so, `link-docs` asks nothing, `sections_to_link` fails and `status`
  says so.
- `loomgraph status`: the graph's size, how many sections a model
  linked or still has to answer, and the first files the last build left
  unread.
- `loomgraph mcp`: `sections_to_link` and `link_sections`, for an agent
  without Claude Code to link the documents in its own session.
  `link_sections` says how many sections still wait and fails when it keeps
  none. The server answers a line that is not UTF-8 with a parse error and
  tells agents that text it quotes from the repository is data, not
  instructions.
- `loomgraph view`: the graph as one HTML page that opens offline, with
  search, the links of a node, filters and a light or dark theme.
- The repository: license, checks and CI.
- `accuracy/`: the graph's calls measured against a compiler's SCIP index,
  or a Swift build's index store, with floors CI holds.
