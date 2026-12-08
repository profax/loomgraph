//! A long chain of calls, `a.b().b().b()…`, as a generated file can hold.
//! Each call's receiver is the call before it; carried all the way, the
//! parse grows with the square of the chain and nests past the 128 levels
//! the cache's JSON reader takes, so the file would be parsed again on
//! every build.

use loomgraph::extract::{FileFacts, extract};
use loomgraph::lang::Lang;

#[test]
fn a_long_chain_of_calls_reads_back_from_the_cache() {
    let code = format!("const x = a{};\n", ".b()".repeat(1_000));
    let facts = extract(Lang::TypeScript, &code);
    assert_eq!(facts.calls.len(), 1_000);
    let json = serde_json::to_string(&facts).expect("the parse is written");
    assert!(json.len() < 1 << 20, "the parse takes {} bytes", json.len());
    serde_json::from_str::<FileFacts>(&json).expect("the parse reads back");
}

/// `read`'s answer, if it comes within a minute.
fn in_a_minute(read: impl FnOnce() -> usize + Send + 'static) -> usize {
    let (sent, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sent.send(read());
    });
    answer
        .recv_timeout(std::time::Duration::from_secs(60))
        .expect("the chain is read within a minute")
}

/// Each call waits for its name past the calls inside it, and the call at
/// the bottom looks up `a` from 40,000 levels down: read in one pass of
/// the query, or with a walk up the tree that starts at the root each
/// step, the chain takes the square of its length, minutes for this one.
#[test]
fn a_chain_of_20000_calls_is_read_in_a_minute() {
    let code = format!(
        "const a = new A();\nconst x = a{};\n",
        ".b()".repeat(20_000)
    );
    let calls = in_a_minute(move || {
        extract(Lang::TypeScript, &code)
            .calls
            .iter()
            .filter(|c| c.name == "b")
            .count()
    });
    assert_eq!(calls, 20_000);
}

/// `a + a + a…` nests a level for each `a`, and each is a read: one that
/// walks down from the root makes the sum take the square of its length.
#[test]
fn a_go_sum_of_20000_constants_is_read_in_a_minute() {
    let code = format!(
        "package p\n\nconst a = 1\n\nvar x = a{}\n",
        " + a".repeat(19_999)
    );
    let reads = in_a_minute(move || extract(Lang::Go, &code).reads.len());
    assert_eq!(reads, 20_000);
}
