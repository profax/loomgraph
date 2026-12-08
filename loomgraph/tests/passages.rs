//! `query` also searches the text under the headings of the documents.

mod common;

use std::process::{Command, Output};

use common::Scratch;
use serde_json::Value;

fn query(dir: &Scratch, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_loomgraph"))
        .arg("query")
        .args(args)
        .current_dir(&dir.0)
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

const OPS: &str = "# Ops\n\nServers run Linux.\n\n## Deploys\n\nA deploy goes out at noon.\nReleases are marked with a git tag after the deploy.\n";

#[test]
fn a_question_finds_the_text_under_a_heading() {
    let dir = Scratch::new();
    dir.save("ops.md", OPS, 1);
    let out = query(&dir, &["how are releases marked"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(
        text(&out).contains(
            "TEXT ops.md#deploys L8: Releases are marked with a git tag after the deploy.\n"
        ),
        "{}",
        text(&out)
    );

    let out = query(&dir, &["how are releases marked", "--json"]);
    let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(answer["passages"][0]["section"], "ops.md#deploys");
    assert_eq!(answer["passages"][0]["line"], 8);

    // One word of four is chance, not an answer.
    let out = query(&dir, &["which invoices were marked unpaid"]);
    assert_eq!(out.status.code(), Some(4), "{out:?}");
}

/// The text stands after the nodes and edges and takes no place from them.
#[test]
fn the_text_of_documents_leaves_the_code_of_an_answer_as_it_was() {
    let dir = Scratch::new();
    dir.save("ops.md", OPS, 1);
    dir.save("src/lib.rs", "pub fn mark_release() {}\n", 1);
    // Without the first line, which names the graph's file as it was given.
    let answer = |args: &[&str]| {
        let all = text(&query(&dir, args));
        all.split_once('\n').unwrap().1.to_owned()
    };
    let with = answer(&["mark release"]);
    let without = answer(&["mark release", "--graph", "loomgraph-out/graph.json"]);
    assert!(without.contains("src/lib.rs::mark_release"), "{without}");
    assert!(!without.contains("TEXT"), "{without}");
    let passages = with
        .strip_prefix(&without)
        .unwrap_or_else(|| panic!("{with}\nagainst\n{without}"));
    assert!(passages.contains("TEXT ops.md#deploys L8"), "{passages}");
}
