# How accuracy is measured

The graph is compared with an index made by tools that know the language's types.
A [SCIP](https://github.com/scip-code/scip) index, such as the one
`rust-analyzer scip` or `scip-typescript` writes, lists every call with the
definition it lands on. Swift has no SCIP indexer, so there the index is the store
the compiler writes during a build.

The projects are open source and pinned to a commit in
[`accuracy/projects.toml`](../accuracy/projects.toml). To measure them yourself:

```
cargo run --release --locked -p accuracy -- run
```

[CONTRIBUTING.md](../CONTRIBUTING.md#layout) lists what this needs. The command
also prints the precision of each [`via`](commands.md#what-a-link-rests-on). CI
fails if a project drops below its floor in `projects.toml`: this repository is
measured on every push, and all the projects once a week.

## Calls

Precision is the share of the graph's calls that the index confirms. Recall is the
share of the index's calls that the graph finds. The last two columns count
everyone who calls a function within three calls, as `impact` does: one missed
call loses all the callers behind it.

| Project | Language | Precision | Recall | Precision, 3 calls | Recall, 3 calls |
| --- | --- | --- | --- | --- | --- |
| loomgraph | Rust | 99.9% | 95.6% | 100.0% | 95.2% |
| [ripgrep](https://github.com/BurntSushi/ripgrep) | Rust | 99.8% | 84.9% | 99.1% | 76.0% |
| [cobra](https://github.com/spf13/cobra) | Go | 99.9% | 99.5% | 100.0% | 99.5% |
| [ky](https://github.com/sindresorhus/ky) | TypeScript | 100.0% | 100.0% | 100.0% | 100.0% |
| [click](https://github.com/pallets/click) | Python | 98.1% | 94.0% | 88.9% | 93.1% |
| [ws](https://github.com/websockets/ws) | JavaScript | 95.9% | 94.3% | 96.0% | 86.5% |
| [postgresql-dart](https://github.com/isoos/postgresql-dart) | Dart | 91.1% | 93.4% | 89.7% | 93.7% |
| [picnic](https://github.com/JakeWharton/picnic) | Kotlin | 100.0% | 98.2% | 100.0% | 86.2% |
| [swift-argument-parser](https://github.com/apple/swift-argument-parser) | Swift | 99.0% | 96.6% | 96.0% | 66.0% |

Most of what is missed is a method called on a value whose type only the compiler
infers, such as a loop variable.

### What counts as a call

A call is a name followed by `(`, or by a closure passed to it, `f { … }`.
Two things aren't counted: a function passed as a value, and a call from outside
any function the index names, such as one in an anonymous callback at the top of a
file.

### Python

A function that a decorator makes, such as `cli` of `@click.group()`, has the type
the decorator says it returns.

### Kotlin

- A bare name in a closure written for `Foo.() -> Unit`, as in `table { row() }`,
  is first looked up on `Foo`, and `x.apply { … }` gives back `x`.
- A factory `fun Cell(…)` beside `class Cell` is a node of its own. `Cell(…)` inside
  the class is the constructor, and elsewhere the factory.
- A call in a property's initializer, which the index puts in the property's
  getter, counts as its class's.

### Swift

- A bare name is looked up in the types around the call, from the innermost out.
  `Tool.parse()` reaches a method that a protocol's extension gives `Tool`.
- A method that an extension adds to a type from outside the project, such as
  `String`, serves a value of an outside type. It also serves a bare name in a type
  that inherits from outside, as in a test that calls the helpers of
  `extension XCTest`.
- `@Option(…)` on a property calls the wrapper's initializer. `case value(String)`
  is a method of its enum, called as `.value("a")`.
- `.f(…)` with no type before the dot is a member of the type its place expects:
  the parameter it's passed for, the type a property declares, or what the function
  returns. In an array literal, it's one value of that array, or what an
  `init(arrayLiteral:)` takes many of. `.init(…)` builds that type.
- Argument labels are part of a name: `xs.append(y)` isn't `append(optional:)`.

## Reads of constants

Reads are compared the same way where there is a SCIP index. A pair is a definition
that reads a constant the graph has a node for. A write isn't a read.

| Project | Language | Precision | Recall |
| --- | --- | --- | --- |
| loomgraph | Rust | 100.0% | 98.5% |
| [ripgrep](https://github.com/BurntSushi/ripgrep) | Rust | 99.4% | 97.1% |
| [cobra](https://github.com/spf13/cobra) | Go | 100.0% | 98.0% |
| [ky](https://github.com/sindresorhus/ky) | TypeScript | 100.0% | 100.0% |
| [click](https://github.com/pallets/click) | Python | 95.9% | 100.0% |
| [ws](https://github.com/websockets/ws) | JavaScript | 100.0% | 100.0% |

- **cobra:** the graph misses six writes, which a Go index doesn't tell from reads,
  and a variable declared once for Windows and once for other systems, where no
  single definition fits.
- **click:** the graph has reads in code the index doesn't see: the bodies of
  `@overload` functions after the first, and code past a `sys.platform` check.
