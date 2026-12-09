//! `symweave` updates itself from a release, here one served on this
//! machine: an archive of the very program under test, which an "older"
//! copy of it takes for a newer version.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{Shutdown, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime};

use common::Scratch;
use sha2::{Digest, Sha256};
use symweave::update::{Outcome, Updater};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const TARGET: &str = if cfg!(windows) {
    "test-windows"
} else {
    "test-unix"
};
const PROGRAM: &str = if cfg!(windows) {
    "symweave.exe"
} else {
    "symweave"
};

/// Starts a program this test has just written. A process that another test
/// starts at the same moment holds a copy of the file open for writing until
/// it becomes its own program, and Linux doesn't run such a file.
fn spawn(command: &mut Command) -> Child {
    for _ in 0..100 {
        match command.spawn() {
            Err(e) if e.kind() == ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(50));
            }
            started => return started.unwrap(),
        }
    }
    panic!("the program stays busy");
}

/// Serves the files of `dir` by their names, and leads `releases/latest` to
/// the page of `version`. Gives the repository's address.
fn serve(dir: PathBuf, version: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let page = format!("{at}/releases/tag/v{version}");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            while lines.next().is_some_and(|l| !l.unwrap().is_empty()) {}
            let path = first.split(' ').nth(1).unwrap();
            let name = path.rsplit('/').next().unwrap();
            let (status, body) = if path == "/releases/latest" {
                (format!("302 Found\r\nLocation: {page}"), vec![])
            } else if path.starts_with("/releases/tag/") {
                ("200 OK".to_owned(), b"a page".to_vec())
            } else {
                match fs::read(dir.join(name)) {
                    Ok(body) => ("200 OK".to_owned(), body),
                    Err(_) => ("404 Not Found".to_owned(), vec![]),
                }
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
            // Closed at once, a connection on Windows can be reset before
            // curl has read the archive: curl is the one to hang up.
            let _ = stream.shutdown(Shutdown::Write);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
            let _ = std::io::copy(&mut stream, &mut std::io::sink());
        }
    });
    at
}

/// A release that holds the program under test, and an installed copy of it
/// that takes itself for 0.0.1.
struct Machine {
    release: Scratch,
    bin: Scratch,
    state: Scratch,
}

impl Machine {
    fn new() -> Machine {
        let machine = Machine {
            release: Scratch::new(),
            bin: Scratch::new(),
            state: Scratch::new(),
        };
        let name = format!("symweave-{VERSION}-{TARGET}");
        let folder = machine.release.0.join(&name);
        fs::create_dir(&folder).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_symweave"), folder.join(PROGRAM)).unwrap();
        let tar = match std::env::var_os("SystemRoot") {
            Some(root) if cfg!(windows) => Path::new(&root).join("System32").join("tar.exe"),
            _ => PathBuf::from("tar"),
        };
        // On Windows `-a` makes a zip, by the name.
        let how = if cfg!(windows) { "-acf" } else { "-czf" };
        let packed = Command::new(tar)
            .args([how, &Machine::archive(), &name])
            .current_dir(&machine.release.0)
            .status()
            .unwrap();
        assert!(packed.success());
        machine.sum();
        fs::write(machine.exe(), "the old program").unwrap();
        machine
    }

    fn archive() -> String {
        let kind = if cfg!(windows) { "zip" } else { "tar.gz" };
        format!("symweave-{VERSION}-{TARGET}.{kind}")
    }

    /// Writes the checksum of the archive as it is now.
    fn sum(&self) {
        let archive = Machine::archive();
        let hash = Sha256::digest(fs::read(self.release.0.join(&archive)).unwrap());
        let hex = hash
            .iter()
            .fold(String::new(), |hex, b| hex + &format!("{b:02x}"));
        self.release.save(
            &format!("{archive}.sha256"),
            &format!("{hex}  {archive}\n"),
            1,
        );
    }

    fn exe(&self) -> PathBuf {
        self.bin.0.join(PROGRAM)
    }

    fn updater(&self, version: &str) -> Updater {
        Updater {
            repository: serve(self.release.0.clone(), VERSION),
            target: TARGET.to_owned(),
            version: version.to_owned(),
            exe: self.exe(),
            state: self.state.0.join("cache"),
        }
    }

    /// The names in the program's folder: an update leaves nothing there.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.bin.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != ".git")
            .collect();
        names.sort();
        names
    }
}

#[test]
fn a_newer_release_takes_the_place_of_the_program() {
    let machine = Machine::new();
    let updater = machine.updater("0.0.1");
    assert!(updater.due(), "never checked");
    assert_eq!(updater.run(), Ok(Outcome::Updated(VERSION.to_owned())));
    assert_eq!(
        fs::read(machine.exe()).unwrap(),
        fs::read(env!("CARGO_BIN_EXE_symweave")).unwrap()
    );
    assert_eq!(machine.names(), [PROGRAM]);
    assert!(!updater.due(), "checked just now");

    let last = updater.state.join("update");
    assert_eq!(fs::read_to_string(&last).unwrap(), "", "nothing failed");
    fs::File::options()
        .write(true)
        .open(&last)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_hours(25))
        .unwrap();
    assert!(updater.due(), "a day has passed");
}

/// A server of an open session runs the program while it is replaced, which
/// Windows allows only by a rename.
#[test]
fn a_running_program_is_replaced_and_goes_on() {
    let machine = Machine::new();
    fs::copy(env!("CARGO_BIN_EXE_symweave"), machine.exe()).unwrap();
    let mut server = spawn(
        Command::new(machine.exe())
            .arg("mcp")
            .current_dir(&machine.bin.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped()),
    );
    assert_eq!(
        machine.updater("0.0.1").run(),
        Ok(Outcome::Updated(VERSION.to_owned()))
    );
    let mut input = server.stdin.take().unwrap();
    writeln!(input, r#"{{"jsonrpc":"2.0","id":1,"method":"ping"}}"#).unwrap();
    let mut reply = String::new();
    BufReader::new(server.stdout.take().unwrap())
        .read_line(&mut reply)
        .unwrap();
    assert!(reply.contains("\"id\":1"), "{reply}");
    drop(input);
    server.wait().unwrap();

    // What Windows could not remove then goes with the next update.
    assert_eq!(
        machine.updater("0.0.1").run(),
        Ok(Outcome::Updated(VERSION.to_owned()))
    );
    assert_eq!(machine.names(), [PROGRAM]);
}

/// An update from loomgraph on Windows leaves the old program, which was
/// running, under loomgraph's own name for such files.
#[test]
fn what_loomgraph_left_goes_with_the_next_update() {
    let machine = Machine::new();
    fs::write(machine.bin.0.join(".loomgraph-old-7.exe"), "old").unwrap();
    fs::create_dir(machine.bin.0.join(".loomgraph-update-7")).unwrap();
    assert_eq!(
        machine.updater("0.0.1").run(),
        Ok(Outcome::Updated(VERSION.to_owned()))
    );
    assert_eq!(machine.names(), [PROGRAM]);
}

#[test]
fn the_same_or_an_older_release_changes_nothing() {
    let machine = Machine::new();
    for version in [VERSION, "999.0.0"] {
        assert_eq!(machine.updater(version).run(), Ok(Outcome::Latest));
    }
    assert_eq!(fs::read(machine.exe()).unwrap(), b"the old program");
}

#[test]
fn an_archive_that_is_not_what_it_should_be_changes_nothing() {
    let refused = |machine: &Machine, why: &str| {
        let updater = machine.updater("0.0.1");
        let failure = updater.run().unwrap_err();
        assert!(failure.contains(why), "{failure}");
        assert_eq!(fs::read(machine.exe()).unwrap(), b"the old program");
        assert_eq!(machine.names(), [PROGRAM]);
        assert_eq!(
            fs::read_to_string(updater.state.join("update")).unwrap(),
            failure,
            "kept for `status`"
        );
        assert!(!updater.due(), "the next try is a day later");
    };

    let machine = Machine::new();
    let archive = machine.release.0.join(Machine::archive());
    let mut bytes = fs::read(&archive).unwrap();
    bytes.push(0);
    fs::write(&archive, bytes).unwrap();
    refused(&machine, "checksum");

    fs::write(&archive, "not an archive").unwrap();
    machine.sum();
    refused(&machine, "tar");

    fs::remove_file(&archive).unwrap();
    refused(&machine, "404");
}

/// A build from source has no archive to come from.
#[test]
fn a_build_from_source_says_it_is_one() {
    let out = Command::new(env!("CARGO_BIN_EXE_symweave"))
        .arg("update")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("built from source"), "{said}");
}
