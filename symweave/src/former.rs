//! Symweave was called loomgraph up to 0.3. What people have from then goes
//! on working: an installed `loomgraph` updates itself to this program and
//! hands over to it, the agents it was connected to are connected anew, and
//! the projects' graphs and the settings are taken over.
//!
//! An old program takes only an archive, a folder and a program of its own
//! name, and one that says `loomgraph <version>`. So each release has that
//! archive too, with this same program in it under the old name.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The name before.
pub const NAME: &str = "loomgraph";

/// The folder a project's graph was kept in.
pub const OUT_DIR: &str = "loomgraph-out";

/// The value of `SYMWEAVE_<name>`, or of the variable's old name.
#[must_use]
pub fn var(name: &str) -> Option<OsString> {
    [format!("SYMWEAVE_{name}"), format!("LOOMGRAPH_{name}")]
        .iter()
        .filter_map(std::env::var_os)
        .find(|v| !v.is_empty())
}

/// What this program does when it bears the old name: says the version the
/// way an old updater expects, or hands over to the `symweave` beside it.
/// Nothing under its own name, or when there is no `symweave` yet.
#[must_use]
pub fn run() -> Option<ExitCode> {
    let exe = std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .ok()?;
    if exe.file_stem() != Some(OsStr::new(NAME)) {
        return None;
    }
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args == ["--version"] {
        println!("{NAME} {}", env!("CARGO_PKG_VERSION"));
        return Some(ExitCode::SUCCESS);
    }
    let new = exe.with_file_name(format!("symweave{}", std::env::consts::EXE_SUFFIX));
    // An old updater runs this once it has put this program in its place.
    let updated = args == ["install", "--only-installed"];
    if updated && let Err(e) = settle(&exe, &new) {
        eprintln!("symweave: can't write {}: {e}", new.display());
        return Some(ExitCode::FAILURE);
    }
    if !new.is_file() {
        return None;
    }
    let mut command = Command::new(&new);
    if updated {
        command.args(["install", "--from-loomgraph"]);
    } else {
        command.args(args);
    }
    Some(hand_over(&mut command, &new))
}

/// Puts a copy of `exe` at `new`, unless a `symweave` is there already: that
/// one updates itself.
fn settle(exe: &Path, new: &Path) -> std::io::Result<()> {
    if new.is_file() {
        return Ok(());
    }
    let partial: PathBuf = new.with_file_name(format!(".symweave-new-{}", std::process::id()));
    std::fs::copy(exe, &partial)
        .and_then(|_| std::fs::rename(&partial, new))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&partial);
        })
}

/// Becomes `command`, or where a process can't, waits for it.
fn hand_over(command: &mut Command, new: &Path) -> ExitCode {
    #[cfg(unix)]
    let failed = std::os::unix::process::CommandExt::exec(command);
    #[cfg(not(unix))]
    let failed = match command.status() {
        Ok(status) => {
            let code = status.code().and_then(|c| u8::try_from(c).ok());
            return ExitCode::from(code.unwrap_or(1));
        }
        Err(e) => e,
    };
    eprintln!("symweave: can't run {}: {failed}", new.display());
    ExitCode::FAILURE
}

/// Takes over the folder `root` has from loomgraph as `out`, with the
/// model's answers in it, which cost a run of `link-docs`. Only a folder
/// loomgraph made, and not a link, which a clone can carry to anywhere.
pub(crate) fn take_over(root: &Path, out: &Path) {
    let old = root.join(OUT_DIR);
    let kind = |path: &Path| std::fs::symlink_metadata(path).map(|m| m.file_type());
    let file = |name: &str| kind(&old.join(name)).is_ok_and(|t| t.is_file());
    if kind(out).is_err()
        && kind(&old).is_ok_and(|t| t.is_dir())
        && file("graph.json")
        && file("stamp")
    {
        // Failing that, the graph is built anew, as in a new project.
        let _ = std::fs::rename(&old, out);
    }
}
