//! `explain`, `path` and `impact` on the Rust sample, whose graph is in
//! `tests/samples/rust.graph`.

mod common;

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Output};

use common::Scratch;
use loomgraph::build::build;
use loomgraph::graph::Graph;
use loomgraph::lookup::{Found, explain, find, impact, path};

fn sample() -> Graph {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples/rust");
    build(&root).expect("the sample builds").0
}

fn id(graph: &Graph, found: &Found) -> String {
    match found {
        Found::One(i) => graph.nodes[*i].id.clone(),
        other => panic!("expected one node, got {other:?}"),
    }
}

#[test]
fn a_node_is_found_by_id_label_end_of_id_or_dotted_name() {
    let graph = sample();
    for name in [
        "src/store.rs::Store::save",
        "Store::save",
        "store.rs::Store::save",
        "Store.save",
        "store::save",
        "save()",
    ] {
        assert_eq!(
            id(&graph, &find(&graph, name)),
            "src/store.rs::Store::save",
            "{name}"
        );
    }
    assert_eq!(id(&graph, &find(&graph, "util.rs")), "src/util.rs");
    // Qualified by the file, as Rust and Go code name it from elsewhere
    for name in ["util::clean", "util.clean", "src::util::clean"] {
        assert_eq!(
            id(&graph, &find(&graph, name)),
            "src/util.rs::clean",
            "{name}"
        );
    }
}

#[test]
fn a_name_that_fits_several_nodes_is_ambiguous() {
    let graph = sample();
    let Found::Many(nodes) = find(&graph, "name") else {
        panic!("`name` is a method of both Named and Store");
    };
    let ids: Vec<&str> = nodes.iter().map(|&i| graph.nodes[i].id.as_str()).collect();
    assert_eq!(ids, ["src/lib.rs::Named::name", "src/lib.rs::Store::name"]);
}

#[test]
fn an_unknown_name_offers_close_ones() {
    let graph = sample();
    let Found::None(close) = find(&graph, "Store save") else {
        panic!("no node is named `Store save`");
    };
    assert_eq!(graph.nodes[close[0]].id, "src/store.rs::Store::save");
    assert_eq!(find(&graph, "zebra"), Found::None(vec![]));
}

#[test]
fn explain_lists_every_edge_by_kind() {
    let graph = sample();
    let Found::One(at) = find(&graph, "Store::save") else {
        panic!("Store::save is one node");
    };
    let got: Vec<(String, Vec<&str>)> = explain(&graph, at)
        .into_iter()
        .map(|(title, links)| {
            let ids = links
                .iter()
                .map(|l| graph.nodes[l.other].id.as_str())
                .collect();
            (title, ids)
        })
        .collect();
    let want = [
        ("Contained in", vec!["src/store.rs::Store"]),
        ("Calls", vec!["src/store.rs::Store::write"]),
        (
            "Called by",
            vec![
                "src/lib.rs::open",
                "src/store.rs::tests::saves",
                "tests/smoke.rs::in_macros",
            ],
        ),
    ];
    assert_eq!(
        got,
        want.map(|(t, ids)| (t.to_owned(), ids)).to_vec(),
        "groups in order, each sorted by id"
    );
}

fn route(graph: &Graph, from: &str, to: &str) -> (Vec<String>, bool) {
    let (Found::One(a), Found::One(b)) = (find(graph, from), find(graph, to)) else {
        panic!("both ends are one node");
    };
    let route = path(graph, a, b).expect("a path");
    let steps = route
        .steps
        .iter()
        .map(|s| {
            let arrow = match (s.edge, s.forward) {
                (None, _) => String::new(),
                (Some(e), true) => format!("--{}--> ", e.relation),
                (Some(e), false) => format!("<--{}-- ", e.relation),
            };
            arrow + &graph.nodes[s.node].id
        })
        .collect();
    (steps, route.follows_direction)
}

#[test]
fn a_path_follows_calls() {
    let graph = sample();
    assert_eq!(
        route(&graph, "open", "Store::write"),
        (
            vec![
                "src/lib.rs::open".to_owned(),
                "--calls--> src/store.rs::Store::save".to_owned(),
                "--calls--> src/store.rs::Store::write".to_owned(),
            ],
            true
        )
    );
}

#[test]
fn a_path_against_the_edges_is_said_so() {
    let graph = sample();
    // Nothing leaves an outside module, so only a path that ignores
    // direction reaches it.
    assert_eq!(
        route(&graph, "serde_json", "Store"),
        (
            vec![
                "module:rust:serde_json".to_owned(),
                "<--imports-- src/store.rs".to_owned(),
                "--contains--> src/store.rs::Store".to_owned(),
            ],
            false
        )
    );
}

#[test]
fn a_path_never_passes_through_an_outside_module() {
    let mut graph = sample();
    // util.rs now imports serde_json too, but that doesn't connect it to
    // store.rs.
    graph.edges.push(loomgraph::graph::Edge {
        source: "src/util.rs".to_owned(),
        target: "module:rust:serde_json".to_owned(),
        relation: "imports".to_owned(),
        file: "src/util.rs".to_owned(),
        line: 1,
        via: None,
    });
    graph.normalize();
    let (steps, _) = route(&graph, "util.rs", "store.rs");
    assert!(
        !steps.iter().any(|s| s.contains("serde_json")),
        "{steps:#?}"
    );
}

/// A heading is found by its text, in any case, or by its file and anchor,
/// and `explain` shows the links to it.
#[test]
fn a_heading_is_found_and_explained() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples/markdown");
    let graph = build(&root).expect("the sample builds").0;
    for name in [
        "Install & setup",
        "install & SETUP",
        "guide.md#install--setup",
    ] {
        assert_eq!(
            id(&graph, &find(&graph, name)),
            "docs/guide.md#install--setup",
            "{name}"
        );
    }
    let Found::One(at) = find(&graph, "Install & setup") else {
        unreachable!("found above");
    };
    let groups: Vec<(String, Vec<&str>)> = explain(&graph, at)
        .into_iter()
        .map(|(title, links)| {
            let ids = links
                .iter()
                .map(|l| graph.nodes[l.other].id.as_str())
                .collect();
            (title, ids)
        })
        .collect();
    assert_eq!(
        groups,
        [
            ("Contained in".to_owned(), vec!["docs/guide.md#guide"]),
            (
                "Links to".to_owned(),
                vec!["docs/guide.md", "docs/my notes.md"]
            ),
            ("Linked from".to_owned(), vec!["README.md"]),
        ]
    );
}

fn run_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_loomgraph"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

#[test]
fn an_answer_with_nothing_in_it_has_an_exit_status_of_its_own() {
    let dir = Scratch::new();
    dir.save("src/a.rs", "fn alpha() {}\n", 1);
    dir.save("src/b.rs", "fn beta() {}\n", 1);

    for json in [false, true] {
        let flag: &[&str] = if json { &["--json"] } else { &[] };
        let out = run_in(&dir.0, &[&["query", "zebra quokka"], flag].concat());
        assert_eq!(out.status.code(), Some(4), "{out:?}");
        assert!(!out.stdout.is_empty(), "the answer still says so: {out:?}");

        let out = run_in(&dir.0, &[&["path", "alpha", "beta"], flag].concat());
        assert_eq!(out.status.code(), Some(5), "{out:?}");
        assert!(!out.stdout.is_empty(), "the answer still says so: {out:?}");
    }

    // An answer keeps 0.
    let out = run_in(&dir.0, &["query", "alpha"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

/// `explain` shows the first sentence of the comment above a definition,
/// or of a Python docstring, in the order it is written.
#[test]
fn explain_shows_the_first_sentence_of_the_doc_comment() {
    let dir = Scratch::new();
    dir.save(
        "store.py",
        "def write_row(row):\n    \"\"\"Insert one row into the ledger table.\n\n    Returns its id.\n    \"\"\"\n    return 1\n",
        0,
    );
    dir.save(
        "lib.rs",
        "/// Opens the store at `path`, creating it\n/// when it is missing. Fails on a link.\n///\n/// # Errors\npub fn open(path: &str) {}\n",
        0,
    );
    dir.save(
        "util.ts",
        "/**\n * Formats a price in cents.\n */\nexport function price(cents: number) {\n  return cents;\n}\n",
        0,
    );
    dir.save("plain.py", "def bare():\n    pass\n", 0);
    let (graph, _) = build(&dir.0).expect("the folder builds");
    let show = |name: &str| {
        loomgraph::answer::explain(&graph, None, name, 2000, "graph.json", false)
            .unwrap_or_else(|_| panic!("{name} is one node"))
    };
    assert!(show("write_row").contains("\n  Insert one row into the ledger table.\n"));
    assert!(
        show("open").contains("\n  Opens the store at `path`, creating it when it is missing.\n")
    );
    assert!(show("price").contains("\n  Formats a price in cents.\n"));
    let bare = show("bare");
    let node = bare
        .lines()
        .position(|l| l.starts_with("NODE "))
        .expect("a NODE line");
    assert!(
        !bare
            .lines()
            .nth(node + 1)
            .unwrap_or_default()
            .starts_with("  ")
    );
}

/// `explain` on the project at `dir`, for an answer of `budget` tokens.
fn explained(dir: &Scratch, name: &str, budget: usize) -> String {
    let (graph, _) = build(&dir.0).expect("the folder builds");
    loomgraph::answer::explain(&graph, Some(&dir.0), name, budget, "graph.json", false)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

#[test]
fn explain_shows_the_code_of_a_definition() {
    let dir = Scratch::new();
    dir.save(
        "a.rs",
        "fn before() {}\n\nfn twice(n: u32) -> u32 {\n    n * 2\n}\n\nfn after() { twice(1); }\n",
        0,
    );
    let shown = explained(&dir, "twice", 2000);
    assert!(
        shown.contains("\nCode:\n3\tfn twice(n: u32) -> u32 {\n4\t    n * 2\n5\t}\n\n"),
        "{shown}"
    );
    assert!(!explained(&dir, "a.rs", 2000).contains("Code:"));
}

/// A node stands for every definition by its id, so the body shows after its
/// overloads.
#[test]
fn explain_shows_the_body_after_its_overloads() {
    let dir = Scratch::new();
    dir.save(
        "a.py",
        "@overload\ndef get(key: int) -> int: ...\n@overload\ndef get(key: str) -> str: ...\ndef get(key):\n    return read(key)\n\nOTHER = 1\n",
        0,
    );
    let shown = explained(&dir, "get", 2000);
    assert!(
        shown.contains("2\tdef get(key: int) -> int: ...\n"),
        "{shown}"
    );
    assert!(
        shown.contains("5\tdef get(key):\n6\t    return read(key)\n"),
        "{shown}"
    );
    assert!(!shown.contains("OTHER"), "{shown}");
}

/// Code longer than its share is cut at a line, says where the rest is and
/// leaves the edges their half.
#[test]
fn long_code_is_cut_and_leaves_room_for_the_edges() {
    let dir = Scratch::new();
    let mut text = "fn long() {\n".to_owned();
    for n in 0..400 {
        let _ = writeln!(text, "    step({n});");
    }
    text.push_str("}\nfn step(n: u32) {}\n");
    for n in 0..100 {
        let _ = writeln!(text, "fn caller_{n}() {{ long(); }}");
    }
    dir.save("a.rs", &text, 0);
    let shown = explained(&dir, "long", 1000);
    let cut = shown
        .lines()
        .find(|l| l.starts_with("... "))
        .expect("the code is cut");
    assert!(cut.ends_with("-402"), "{cut}");
    assert!(shown.matches("::caller_").count() > 3, "{shown}");
    assert!(shown.len() < 4000, "{}", shown.len());
}

/// A clone can carry a graph that names any file of the machine: code is
/// read only from inside the project.
#[test]
fn code_outside_the_project_is_not_read() {
    let dir = Scratch::new();
    dir.save("secret.rs", "fn key() { hidden(); }\n", 0);
    dir.save("project/a.rs", "fn key() { open(); }\n", 0);
    let root = dir.0.join("project");
    let (mut graph, _) = build(&root).expect("the folder builds");
    let show = |graph: &Graph| {
        loomgraph::answer::explain(graph, Some(&root), "key", 2000, "graph.json", false)
            .expect("key is one node")
    };
    assert!(show(&graph).contains("open();"));
    let node = graph.nodes.iter_mut().find(|n| n.label == "key");
    node.expect("key is a node").file = "../secret.rs".to_owned();
    let shown = show(&graph);
    assert!(
        !shown.contains("hidden") && !shown.contains("Code:"),
        "{shown}"
    );
}

/// What `explain` shows under the node `name` of `file`, if anything.
fn summary_of(file: &str, text: &str, name: &str) -> Option<String> {
    let dir = Scratch::new();
    dir.save(file, text, 0);
    let (graph, _) = build(&dir.0).expect("the folder builds");
    let shown = loomgraph::answer::explain(&graph, None, name, 2000, "graph.json", false)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let after = shown.lines().skip_while(|l| !l.starts_with("NODE ")).nth(1);
    after?.strip_prefix("  ").map(str::to_owned)
}

/// Only the marks of the comment go: what the text itself ends or starts
/// with stays, and a full stop inside a sentence doesn't end it.
#[test]
fn a_summary_keeps_the_text_as_written() {
    for (file, text, want) in [
        ("a.rs", "/// Parses C#\nfn f() {}\n", "Parses C#"),
        (
            "a.rs",
            "/// Prints \"hello\"\nfn f() {}\n",
            "Prints \"hello\"",
        ),
        (
            "a.py",
            "# *args go to the parent\ndef f():\n    pass\n",
            "*args go to the parent",
        ),
        (
            "a.py",
            "def f():\n    r'''\"Raw\" mode.'''\n",
            "\"Raw\" mode.",
        ),
        (
            "a.rs",
            "/// Reads a file, e.g. a log. Fails on a link.\nfn f() {}\n",
            "Reads a file, e.g. a log.",
        ),
        (
            "a.rs",
            "/// Needs Rust 1.100. or so, i.e. a new one\nfn f() {}\n",
            "Needs Rust 1.100. or so, i.e. a new one",
        ),
        (
            "a.c",
            "/*****************\n * Opens the port.\n *****************/\nint f(void) { return 0; }\n",
            "Opens the port.",
        ),
    ] {
        assert_eq!(summary_of(file, text, "f").as_deref(), Some(want), "{text}");
    }
}

/// Documentation tags are not the description: C# wraps it in `<summary>`,
/// Doxygen names it `@brief`, and a comment of only `@param` has none.
#[test]
fn a_summary_leaves_out_documentation_tags() {
    for (file, text, want) in [
        (
            "a.cs",
            "class A {\n  /// <summary>\n  /// Saves the <see cref=\"Order\"/> to disk.\n  /// </summary>\n  /// <param name=\"x\">Where.</param>\n  void f(int x) {}\n}\n",
            Some("Saves the Order to disk."),
        ),
        (
            "A.java",
            "class A {\n  /**\n   * Returns a {@link Order} by id\n   * @param id its id\n   */\n  void f(int id) {}\n}\n",
            Some("Returns a Order by id"),
        ),
        (
            "a.c",
            "/** @brief Opens the port. */\nint f(void) { return 0; }\n",
            Some("Opens the port."),
        ),
        ("a.ts", "/** @param {number} x */\nfunction f(x) {}\n", None),
        (
            "a.go",
            "package a\n\n// f adds.\n//\n//go:noinline\nfunc f() {}\n",
            Some("f adds."),
        ),
        ("a.go", "package a\n\n//go:noinline\nfunc f() {}\n", None),
    ] {
        assert_eq!(summary_of(file, text, "f").as_deref(), want, "{text}");
    }
}

/// Two definitions of one file are always two steps apart through the file,
/// and two files that import each other three; the calls between them say
/// more, however many they are.
#[test]
fn a_path_takes_the_chain_of_calls_before_a_shorter_way_through_files() {
    let dir = Scratch::new();
    dir.save(
        "m.py",
        "from n import far\n\n\ndef leaf():\n    far()\n\n\ndef b():\n    leaf()\n\n\ndef a():\n    b()\n\n\ndef top():\n    a()\n\n\ndef alone():\n    pass\n",
        0,
    );
    dir.save("n.py", "def far():\n    pass\n", 0);
    let (graph, _) = build(&dir.0).expect("the folder builds");
    let chain = [
        "m.py::top",
        "--calls--> m.py::a",
        "--calls--> m.py::b",
        "--calls--> m.py::leaf",
        "--calls--> n.py::far",
    ];
    assert_eq!(
        route(&graph, "top", "leaf"),
        (chain[..4].iter().map(ToString::to_string).collect(), true)
    );
    assert_eq!(
        route(&graph, "top", "far"),
        (chain.iter().map(ToString::to_string).collect(), true)
    );
    // With no such chain the file still connects them.
    assert_eq!(
        route(&graph, "top", "alone").0,
        [
            "m.py::top",
            "<--contains-- m.py",
            "--contains--> m.py::alone"
        ]
    );
}

/// What a change to `name` touches: `steps id`, a `test` marked, and the
/// documents.
fn touched(graph: &Graph, name: &str) -> (Vec<String>, Vec<String>) {
    let Found::One(at) = find(graph, name) else {
        panic!("{name} is one node");
    };
    let impact = impact(graph, at);
    let reached = impact
        .reached
        .iter()
        .map(|r| {
            let test = if r.test { " test" } else { "" };
            format!(
                "{} {} {} {}{test}",
                r.steps, graph.nodes[r.node].id, r.edge.relation, graph.nodes[r.uses].label
            )
        })
        .collect();
    let documents = impact
        .documents
        .iter()
        .map(|l| graph.nodes[l.other].id.clone())
        .collect();
    (reached, documents)
}

#[test]
fn a_change_touches_what_uses_it_step_by_step() {
    let graph = sample();
    assert_eq!(
        touched(&graph, "Store::write").0,
        [
            "1 src/store.rs::Store::save calls Store::write",
            "2 src/lib.rs::open calls Store::save",
            "2 src/store.rs::tests::saves calls Store::save test",
            "2 tests/smoke.rs::in_macros calls Store::save test",
            "3 src/lib.rs::both calls open",
            "3 tests/smoke.rs::opens calls open test",
        ]
    );
}

/// A trait's implementer depends on it, and a type is all its methods, the
/// one in another file included; what they call in each other is the change
/// itself.
#[test]
fn a_change_to_a_type_is_a_change_to_all_it_holds() {
    let graph = sample();
    assert_eq!(
        touched(&graph, "Named").0,
        ["1 src/store.rs::Store implements Named"]
    );
    let (reached, _) = touched(&graph, "Store");
    assert!(
        reached.contains(&"1 src/store.rs::describe calls Store::new".to_owned()),
        "{reached:#?}"
    );
    assert!(
        !reached.iter().any(|r| r.contains("rs::Store")),
        "{reached:#?}"
    );
}

/// A file that declares another as its module doesn't hold its code, and a
/// file that imports the changed one is named only when nothing in it is.
#[test]
fn a_change_to_a_file_touches_the_files_that_import_it() {
    let graph = sample();
    let (reached, _) = touched(&graph, "src/lib.rs");
    assert!(
        reached.contains(&"1 tests/smoke.rs::opens references LIMIT test".to_owned()),
        "{reached:#?}"
    );
    assert!(
        !reached
            .iter()
            .any(|r| r.contains("imports") || r.contains("describe")),
        "{reached:#?}"
    );

    let dir = Scratch::new();
    dir.save(
        "base.py",
        "def ping():\n    pong()\n\n\ndef pong():\n    ping()\n",
        0,
    );
    dir.save("plain.py", "import base\n", 0);
    dir.save("far.py", "import plain\n", 0);
    dir.save(
        "docs/guide.md",
        "# Guide\n\n## Pinging\n\nCall `base.ping()` first.\n",
        0,
    );
    let (graph, _) = build(&dir.0).expect("the folder builds");
    // Who imports an importer is not touched, and the two that call each
    // other don't go round.
    assert_eq!(
        touched(&graph, "base.py"),
        (
            vec!["1 plain.py imports base.py".to_owned()],
            vec!["docs/guide.md#pinging".to_owned()]
        )
    );
    assert_eq!(
        touched(&graph, "ping"),
        (
            vec!["1 base.py::pong calls ping".to_owned()],
            vec!["docs/guide.md#pinging".to_owned()]
        )
    );
}

#[test]
fn impact_names_the_near_code_and_counts_the_rest() {
    let dir = Scratch::new();
    dir.save(
        "src/chain.rs",
        "fn a() {}\nfn b() { a(); }\nfn c() { b(); }\nfn d() { c(); }\nfn e() { d(); }\n",
        1,
    );
    dir.save("src/twin.rs", "fn twin() {}\n", 1);
    dir.save("src/other.rs", "fn twin() {}\n", 1);
    let out = run_in(&dir.0, &["impact", "a"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("may touch: code 4, tests 0, documents 0."),
        "{text}"
    );
    assert!(
        text.contains(
            "\n3 steps away (1):\n  <-- src/chain.rs::d (function, L4) calls c at src/chain.rs:4 (via file)\n"
        ),
        "{text}"
    );
    assert!(!text.contains("chain.rs::e"), "{text}");
    assert!(
        text.contains("1 more in 1 file: src/chain.rs (1)"),
        "{text}"
    );

    let out = run_in(&dir.0, &["impact", "a", "--depth", "4"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("\n4 steps away (1):\n  <-- src/chain.rs::e"),
        "{text}"
    );
    assert!(!text.contains("further"), "{text}");

    // JSON is whole, whatever the depth.
    let out = run_in(&dir.0, &["impact", "a", "--json", "--depth", "1"]);
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let reached = json["reached"].as_array().unwrap();
    assert_eq!(reached.len(), 4, "{json}");
    assert_eq!(reached[3]["steps"], 4, "{json}");
    assert_eq!(reached[3]["uses"], "src/chain.rs::d", "{json}");
    assert_eq!(reached[3]["node"]["id"], "src/chain.rs::e", "{json}");

    assert_eq!(run_in(&dir.0, &["impact", "twin"]).status.code(), Some(3));
    assert_eq!(run_in(&dir.0, &["impact", "zebra"]).status.code(), Some(4));
}
