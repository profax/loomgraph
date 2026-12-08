# Agents

```
loomgraph install
```

connects loomgraph to the agents it finds on your computer and skips the ones
that aren't there. Run it again if you move loomgraph or replace it by hand.
`loomgraph uninstall` takes it all back.

| Agent | What it gets |
| --- | --- |
| Claude Code | A plugin: a skill and hooks |
| Antigravity | The MCP server and a plugin of its own |
| Codex, Gemini CLI, Cursor | The MCP server |

## Claude Code

The plugin has Claude ask the graph before it searches files. It needs
`loomgraph` on your `PATH`, and `install` tells you if it isn't there.

- **The skill** tells Claude when the graph answers better than a search, and
  lets it run `query`, `explain`, `path`, and `impact` without asking you.
- **When a session starts,** one hook tells Claude about the graph, and another
  brings the graph up to date in the background.
- **The first time** Claude or a subagent searches the code or opens a source
  file, a third hook reminds it of the graph.

The hooks are there because a model told only by the skill tends to search
first. Told when the session starts, it asks the graph first.

`install` keeps a copy of the plugin in your data folder, and Claude Code reads
it there. You can also get the plugin from this repository, without `install`:

```
/plugin install loomgraph --marketplace profax/loomgraph
```

## Antigravity

`install` adds the server with `agy mcp add` and a plugin with `agy plugin
install`. The plugin has a skill that names the server's tools and a hook that
tells the agent about the graph when a session starts.

`install` also allows the four tools that read the graph in Antigravity's
`settings.json`. When there is no one to ask, as in `agy -p`, Antigravity refuses
a tool that no rule allows, and the agent goes on without the graph.

Antigravity runs hooks one at a time and waits for each, so the graph is built by
the first question, not in the background. There is no reminder at the first
search either: a hook before a tool can only allow or refuse it.

## Codex, Gemini CLI, and Cursor

These agents run `loomgraph mcp`. `install` adds it with `codex mcp add` and
`gemini mcp add --scope user`. For Cursor, it adds an entry to
`~/.cursor/mcp.json` and leaves the rest of the file as it was. The server is
named by the program's full path, so an agent started outside a shell finds it
too.

## Other agents

Any agent that takes MCP servers can run `loomgraph mcp`. See
[the MCP server](commands.md#mcp).
