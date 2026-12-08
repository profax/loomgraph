//! The code of a definition, read from its file when an answer shows it.
//! The graph holds where the code starts and ends, not the code.

use std::fmt::Write as _;
use std::path::Path;

use crate::build::MAX_PARSE;
use crate::graph::{self, Node};

/// The code of one node, with the number of each line in its file. A node
/// that stands for several definitions has the lines of all.
pub(crate) struct Source(Vec<(u32, String)>);

impl Source {
    /// The code of `node` in the project at `root`; none for a node that is
    /// not a definition, or when its file can't be read. The file must be
    /// inside `root`, links followed: a clone can carry a graph that names
    /// any file of the machine.
    pub(crate) fn read(root: &Path, node: &Node) -> Option<Source> {
        if node.end == 0 {
            return None;
        }
        let root = root.canonicalize().ok()?;
        let path = root.join(&node.file).canonicalize().ok()?;
        if !path.starts_with(&root) {
            return None;
        }
        let text = graph::read_capped(&path, MAX_PARSE).ok()?;
        let held = |line: u32| {
            std::iter::once(&(node.line, node.end))
                .chain(&node.more)
                .any(|&(first, last)| (first..=last).contains(&line))
        };
        let lines: Vec<(u32, String)> = (1..)
            .zip(text.lines())
            .filter(|&(number, _)| held(number))
            .map(|(number, line)| (number, line.trim_end().to_owned()))
            .collect();
        (!lines.is_empty()).then_some(Source(lines))
    }

    /// The code as it is in the file.
    pub(crate) fn text(&self) -> String {
        let lines: Vec<&str> = self.0.iter().map(|(_, line)| line.as_str()).collect();
        lines.join("\n")
    }

    /// The code with the number of each line, as many whole lines as fit in
    /// `chars`, and where the rest is. Nothing when not even the first fits.
    pub(crate) fn render(&self, file: &str, chars: usize) -> String {
        let mut text = String::new();
        let mut shown = 0;
        for (number, line) in &self.0 {
            let line = format!("{number}\t{line}\n");
            if text.len() + line.len() > chars {
                break;
            }
            text.push_str(&line);
            shown += 1;
        }
        if shown > 0
            && let [(next, _), ..] = &self.0[shown..]
            && let Some((last, _)) = self.0.last()
        {
            let left = self.0.len() - shown;
            let _ = writeln!(
                text,
                "... {left} more {}: {file} L{next}-{last}",
                if left == 1 { "line" } else { "lines" },
            );
        }
        text
    }
}
