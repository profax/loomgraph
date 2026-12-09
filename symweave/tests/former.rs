//! What people have from loomgraph, as Symweave was called up to 0.3, goes
//! on working: the program, the agents' connections, the projects' graphs.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::Scratch;

const SUFFIX: &str = std::env::consts::EXE_SUFFIX;

/// A copy of the program under test called `name` in `dir`.
fn copy(dir: &Path, name: &str) -> PathBuf {
    let to = dir.join(format!("{name}{SUFFIX}"));
    fs::copy(env!("CARGO_BIN_EXE_symweave"), &to).unwrap();
    to
}

fn run(program: &Path, args: &[&str], home: &Path, path: &Path) -> Output {
    run_in(home, program, args, home, path)
}

fn run_in(dir: &Path, program: &Path, args: &[&str], home: &Path, path: &Path) -> Output {
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(dir)
        .env("HOME", home)
        .env("PATH", path)
        .env_remove("XDG_DATA_HOME")
        .env_remove("XDG_CACHE_HOME");
    if cfg!(windows) {
        command.env("LOCALAPPDATA", home.join("local"));
    }
    for _ in 0..100 {
        match command.output() {
            // Another test's process may still hold the new file open.
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            out => return out.unwrap(),
        }
    }
    panic!("the program stays busy");
}

/// The updater of 0.2 and 0.3 takes only a program that says this.
#[test]
fn under_the_old_name_it_says_the_version_the_old_updater_expects() {
    let bin = Scratch::new();
    let old = copy(&bin.0, "loomgraph");
    let out = run(&old, &["--version"], &bin.0, &bin.0);
    let said = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        said.trim(),
        concat!("loomgraph ", env!("CARGO_PKG_VERSION"))
    );
    let new = copy(&bin.0, "symweave");
    let out = run(&new, &["--version"], &bin.0, &bin.0);
    let said = String::from_utf8(out.stdout).unwrap();
    assert_eq!(said.trim(), concat!("symweave ", env!("CARGO_PKG_VERSION")));
}

/// The old updater ends with `loomgraph install --only-installed`.
#[test]
fn after_an_update_symweave_is_beside_and_the_old_name_hands_over_to_it() {
    let (bin, home) = (Scratch::new(), Scratch::new());
    let old = copy(&bin.0, "loomgraph");
    let out = run(&old, &["install", "--only-installed"], &home.0, &bin.0);
    assert!(out.status.success(), "{out:?}");
    let new = bin.0.join(format!("symweave{SUFFIX}"));
    assert_eq!(fs::read(&new).unwrap(), fs::read(&old).unwrap());

    // The exit status is the new program's too: 4 is a name that fits none.
    let project = Scratch::new();
    project.save("lib.rs", "pub fn run() {}\n", 1);
    let out = run_in(&project.0, &old, &["explain", "run"], &home.0, &bin.0);
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(said.contains("lib.rs::run"), "{out:?}");
    let out = run_in(&project.0, &old, &["explain", "absent"], &home.0, &bin.0);
    assert_eq!(out.status.code(), Some(4), "{out:?}");
}

/// The system gives the program's path as `\\?\C:\…`, which `cmd` doesn't run.
#[cfg(windows)]
#[test]
fn an_agent_gets_a_path_that_cmd_runs() {
    let (bin, home) = (Scratch::new(), Scratch::new());
    let new = copy(&bin.0, "symweave");
    home.save(".cursor/mcp.json", "{}", 1);
    let out = run(&new, &["install"], &home.0, &bin.0);
    assert!(out.status.success(), "{out:?}");
    let text = fs::read_to_string(home.0.join(".cursor/mcp.json")).unwrap();
    let cursor: serde_json::Value = serde_json::from_str(&text).unwrap();
    let path = cursor["mcpServers"]["symweave"]["command"]
        .as_str()
        .unwrap();
    assert!(!path.starts_with(r"\\?\"), "{path}");
    let out = Command::new("cmd")
        .args(["/c", path, "--version"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

/// A folder of a graph, as loomgraph left it, with a model's answers.
fn old_graph(project: &Scratch) {
    for (name, text) in [
        ("graph.json", "{}"),
        ("stamp", "0\n"),
        (".gitignore", "*\n"),
        ("about.json", "the answers"),
    ] {
        project.save(&format!("loomgraph-out/{name}"), text, 1);
    }
}

#[test]
fn a_projects_folder_is_taken_over_with_the_models_answers() {
    let project = Scratch::new();
    project.save("lib.rs", "pub fn run() {}\n", 1);
    old_graph(&project);
    symweave::fresh::ensure(&project.0).unwrap();
    assert!(!project.0.join("loomgraph-out").exists());
    assert_eq!(
        fs::read_to_string(project.0.join("symweave-out/about.json")).unwrap(),
        "the answers"
    );
}

/// Outside git, the graph itself marks the project.
#[test]
fn a_project_known_only_by_its_old_graph_is_still_found() {
    let project = Scratch::new();
    fs::remove_dir_all(project.0.join(".git")).unwrap();
    project.save("src/lib.rs", "pub fn run() {}\n", 1);
    old_graph(&project);
    assert_eq!(
        symweave::fresh::project(&project.0.join("src")).unwrap(),
        project.0
    );
}

#[test]
fn a_folder_of_that_name_that_loomgraph_did_not_make_stays() {
    let project = Scratch::new();
    project.save("lib.rs", "pub fn run() {}\n", 1);
    project.save("loomgraph-out/notes.txt", "mine", 1);
    symweave::fresh::ensure(&project.0).unwrap();
    assert!(project.0.join("loomgraph-out/notes.txt").is_file());
}

#[cfg(unix)]
mod agents {
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use serde_json::{Value, json};

    /// A `loomgraph` just updated, beside stand-ins for the agents' commands
    /// that write their arguments to `calls`; `then` is what `codex` does.
    fn machine(then: &str) -> (Scratch, Scratch, PathBuf) {
        let (bin, home) = (Scratch::new(), Scratch::new());
        let calls = home.0.join("calls");
        for agent in ["claude", "agy", "codex", "gemini"] {
            let then = match agent {
                "codex" => then,
                "gemini" => "echo 'Server \"loomgraph\" not found'",
                _ => "exit 0",
            };
            let path = bin.0.join(agent);
            let script = format!(
                "#!/bin/sh\necho \"{agent} $*\" >> '{}'\n{then}\n",
                calls.display()
            );
            fs::write(&path, script).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        home.save(".local/share/loomgraph/claude/plugin/x", "", 1);
        home.save(
            ".cursor/mcp.json",
            r#"{"mcpServers": {"loomgraph": {"command": "x"}, "other": {}}}"#,
            1,
        );
        let old = copy(&bin.0, "loomgraph");
        (bin, home, old)
    }

    #[test]
    fn the_agents_loomgraph_was_connected_to_are_moved_and_no_others() {
        let (bin, home, old) = machine("exit 0");
        let out = run(&old, &["install", "--only-installed"], &home.0, &bin.0);
        assert!(out.status.success(), "{out:?}");
        let calls = fs::read_to_string(home.0.join("calls")).unwrap();
        let at = |call: &str| {
            calls
                .lines()
                .position(|l| l.starts_with(call))
                .unwrap_or_else(|| panic!("{call}:\n{calls}"))
        };
        // The new plugin first: if it fails, the old one is still there.
        assert!(
            at("claude plugin install symweave ")
                < at("claude plugin uninstall loomgraph@loomgraph")
        );
        let server = fs::canonicalize(bin.0.join("symweave")).unwrap();
        at(&format!(
            "codex mcp add symweave -- {} mcp",
            server.display()
        ));
        assert!(!calls.contains("gemini mcp add"), "{calls}");
        assert!(!calls.contains("agy "), "{calls}");
        assert!(!home.0.join(".local/share/loomgraph").exists());

        let text = fs::read_to_string(home.0.join(".cursor/mcp.json")).unwrap();
        let cursor: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            cursor["mcpServers"],
            json!({
                "other": {},
                "symweave": { "command": server, "args": ["mcp"] },
            })
        );
    }

    #[test]
    fn an_agent_that_refuses_fails_the_move_and_the_others_are_moved() {
        let (bin, home, old) = machine("echo 'config is locked' >&2; exit 3");
        let out = run(&old, &["install", "--only-installed"], &home.0, &bin.0);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(said.contains("Codex: failed:"), "{said}");
        assert!(said.contains("config is locked"), "{said}");
        assert!(said.contains("Claude Code: plugin installed"), "{said}");
    }

    /// Someone who takes Symweave by hand has both connected until then.
    #[test]
    fn install_by_hand_takes_the_old_connections_back() {
        let (bin, home, _) = machine("exit 0");
        let new = copy(&bin.0, "symweave");
        let out = run(&new, &["install"], &home.0, &bin.0);
        assert!(out.status.success(), "{out:?}");
        let calls = fs::read_to_string(home.0.join("calls")).unwrap();
        for call in [
            "claude plugin uninstall loomgraph@loomgraph",
            "codex mcp remove loomgraph",
            "agy plugin uninstall loomgraph",
        ] {
            assert!(calls.contains(call), "{call}:\n{calls}");
        }
        let text = fs::read_to_string(home.0.join(".cursor/mcp.json")).unwrap();
        assert!(!text.contains("loomgraph"), "{text}");
    }
}
