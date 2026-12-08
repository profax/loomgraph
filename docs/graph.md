# What the graph holds

The graph comes from parsing your files with
[tree-sitter](https://tree-sitter.github.io/tree-sitter/). No model decides what
is in it. The same files, with the same answers kept from `link-docs`, give the
same bytes in `graph.json`.

loomgraph reads the files that `.gitignore`, `.ignore`, and your global git ignore
file don't exclude. Every file is a node. Code also gives:

- **nodes** for its functions, methods, types, and constants
- **links** for what contains, calls, imports, implements, and extends what, and
  which constants a function reads

A call or a read is linked only when exactly one definition fits. If none or
several do, there is no link.

## Calls on a value

In Java, C#, PHP, Ruby, Rust, Python, Go, TypeScript, JavaScript, Kotlin, Dart,
Swift, Scala, Groovy, and Zig, a method called on a variable is looked up in the
type the variable is declared with (`Gson gson`, `var gson = new Gson()`,
`gson = Gson.new`) and the types it extends.

A call on what a method returns, such as
`new GsonBuilder().setPrettyPrinting().create()`, takes the return type the method
declares, or in Ruby the `Foo.new` its body ends with. A C# or Scala extension
method counts as a method of the type it extends.

A call on a literal, on another kind of expression, or on a variable of a type
from outside the project gives no link.

Two languages work differently:

- **Lua** declares no types. A call through a value is linked only when the value
  is a module that a `require` binds, a table of the file, a global table, or
  `self`.
- **Elixir** calls name their module or none. `Mod.f()` is read through the file's
  `alias`es, and a bare `f()` is looked up in its own module and the ones the file
  imports. A call through a variable gives no link.

## Constants

- **TypeScript and JavaScript:** a top-level `const`, or a `let` named in
  capitals, unless it's a function or a module bound by `require` or `import()`. A
  `const` whose name isn't in capitals (`stop`, `cardClass`) is read only in a file
  that declares that name once, so a parameter or a local of the same name never
  takes its links.
- **Python:** a name in capitals in a class body is a constant of the class, read
  as `Kind.ADMIN`, `self.ADMIN`, or `cls.ADMIN`.
- **Go:** every top-level `const` and `var`. It's read by its bare name anywhere in
  its package, unless a parameter or a local of the same name hides it, and as
  `store.Max` from another package.

## Documents

A Markdown document gives a node for each heading, nested as the headings are. A
heading is named by its file and the anchor GitHub gives it:
`docs/guide.md#install--setup`. A page without a `#` heading, as Starlight and
Astro write them, gets one from the `title` in its front matter, with the anchor
`_top`.

Two kinds of links come from the text:

- **`links`**, for each link to a file or a heading in the project
- **`mentions`**, for text in backticks that names a file (`src/store.rs`,
  `store.rs:12`) or exactly one definition (`Store::save`, `tax.Rate`,
  `open_store`, `run()`). A plain word such as `build` or `Windows` gives none.

[`link-docs`](commands.md#link-docs) adds a third kind, `about`, from a model.

## Languages

| Language | What is read besides functions, types, and calls |
| --- | --- |
| TypeScript, JavaScript | TSX and JSX too |
| Groovy | Gradle scripts too |
| SQL | `.sql` files, and the tables that a string in your code creates |
| Nix | Functions, systemd units, imports, and packages |
| Terraform | Resources, data sources, variables, locals, outputs, modules, and the references between them |
| CSS | Classes and custom properties, and the markup and scripts that name them |
| `package.json` | Scripts |
| GitHub Actions | Jobs |

A file with no extension is read in the language of the program its first line
names, as `#!/usr/bin/env python3` or `#!/bin/sh` do. That works for Python,
shell, Node.js, Ruby, PHP, Lua, Elixir, and PowerShell.

The goal is every language that
[Graphify](https://github.com/Graphify-Labs/graphify) reads, and a few it doesn't,
such as Nix. Each language comes with a sample project and the graph it must give,
in `loomgraph/tests/samples/`. To add one, see
[CONTRIBUTING.md](../CONTRIBUTING.md#adding-a-language).
