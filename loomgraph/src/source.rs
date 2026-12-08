//! The code of a definition, read from its file when an answer shows it.
//! The graph holds where the code starts and ends, not the code.

use std::fmt::Write as _;
use std::path::Path;

use crate::build::MAX_PARSE;
use crate::graph::{self, Node};

/// The code of one definition.
pub(crate) struct Source {
    /// The line of the file the code starts on, 1-based.
    first: u32,
    lines: Vec<String>,
}

impl Source {
    /// The code of `node` in the project at `root`; none for a node that is
    /// not a definition, or when its file can't be read. The file must be
    /// inside `root`, links followed: a clone can carry a graph that names
    /// any file of the machine.
    pub(crate) fn read(root: &Path, node: &Node) -> Option<Source> {
        if node.end == 0 || node.end < node.line {
            return None;
        }
        let root = root.canonicalize().ok()?;
        let path = root.join(&node.file).canonicalize().ok()?;
        if !path.starts_with(&root) {
            return None;
        }
        let text = graph::read_capped(&path, MAX_PARSE).ok()?;
        let skip = usize::try_from(node.line).ok()?.checked_sub(1)?;
        let count = usize::try_from(node.end - node.line).ok()? + 1;
        let lines: Vec<String> = text
            .lines()
            .skip(skip)
            .take(count)
            .map(|l| l.trim_end().to_owned())
            .collect();
        (!lines.is_empty()).then_some(Source {
            first: node.line,
            lines,
        })
    }

    /// The code as it is in the file.
    pub(crate) fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// The code with the number of each line, as many whole lines as fit in
    /// `chars`, and where the rest is. Nothing when not even the first fits.
    pub(crate) fn render(&self, file: &str, chars: usize) -> String {
        let mut text = String::new();
        let mut shown = 0;
        for (number, line) in (self.first..).zip(&self.lines) {
            let line = format!("{number}\t{line}\n");
            if text.len() + line.len() > chars {
                break;
            }
            text.push_str(&line);
            shown += 1;
        }
        let left = self.lines.len() - shown;
        if shown > 0 && left > 0 {
            let last = u64::from(self.first) + self.lines.len() as u64 - 1;
            let _ = writeln!(
                text,
                "... {left} more {}: {file} L{}-{last}",
                if left == 1 { "line" } else { "lines" },
                u64::from(self.first) + shown as u64,
            );
        }
        text
    }
}
