//! The sections of the documents whose text answers a question. The graph
//! holds headings, not the text under them, so the text is read from the
//! files when a question is asked.
//!
//! What is found stands apart from the nodes of the answer and takes no
//! place from them. Ranked together with code, the text pushed out the code
//! a question was about: prose shares its plain words with any question.

use std::collections::HashSet;
use std::path::Path;

use rayon::prelude::*;
use serde::Serialize;

use crate::about::{self, Section};
use crate::graph::Graph;
use crate::query::{self, close};

/// How many sections an answer shows.
const SHOWN: usize = 3;

/// The longest part of a line an answer shows, in characters.
const EXCERPT: usize = 200;

/// The line of a section that answers a question best.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Passage {
    /// The section's node: `docs/ops.md#releases`.
    pub section: String,
    pub file: String,
    pub line: u32,
    /// The line, or the part of a long one around the first word found.
    pub text: String,
}

/// The sections under `root` whose text holds at least half of the words of
/// `question`, best first.
#[must_use]
pub fn find(root: &Path, graph: &Graph, question: &str) -> Vec<Passage> {
    let terms = query::terms(question);
    if terms.is_empty() {
        return vec![];
    }
    let sections = about::sections(root, graph);
    let read: Vec<(Vec<bool>, usize)> = sections
        .par_iter()
        .map(|s| {
            let words: HashSet<String> = query::words(&s.text).into_iter().collect();
            (held(&terms, words.iter()), words.len())
        })
        .collect();
    #[expect(clippy::cast_precision_loss, reason = "counts are far below 2^52")]
    let weights: Vec<f64> = (0..terms.len())
        .map(|t| {
            let with = read.iter().filter(|(held, _)| held[t]).count() as f64;
            (1.0 + read.len() as f64 / (1.0 + with)).ln()
        })
        .collect();
    #[expect(clippy::cast_precision_loss, reason = "counts are far below 2^52")]
    let mean = read.iter().map(|(_, n)| *n).sum::<usize>() as f64 / read.len().max(1) as f64;
    let mut ranked: Vec<(f64, &Section)> = read
        .iter()
        .zip(&sections)
        .filter(|((held, _), _)| held.iter().filter(|h| **h).count() * 2 >= terms.len())
        .map(|((held, length), section)| {
            // A long section holds many words by chance.
            #[expect(clippy::cast_precision_loss, reason = "counts are far below 2^52")]
            let long = 0.5 + 0.5 * (*length as f64 / mean);
            (weight(held, &weights) / long.max(1.0).sqrt(), section)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
    ranked
        .into_iter()
        .take(SHOWN)
        .map(|(_, section)| best_line(section, &terms, &weights))
        .collect()
}

/// Which of `terms` are among `words`.
fn held<'w>(terms: &[String], words: impl Iterator<Item = &'w String>) -> Vec<bool> {
    let mut held = vec![false; terms.len()];
    for w in words {
        for (t, held) in terms.iter().zip(&mut held) {
            *held |= w == t || close(w, t);
        }
    }
    held
}

fn weight(held: &[bool], weights: &[f64]) -> f64 {
    held.iter()
        .zip(weights)
        .filter(|(held, _)| **held)
        .map(|(_, w)| w)
        .sum()
}

/// The line of `section` that holds the most of `terms`, the first of
/// equals, but a line of its text rather than its heading.
fn best_line(section: &Section, terms: &[String], weights: &[f64]) -> Passage {
    let mut best = (0.0, 0, section.title.as_str());
    for (at, line) in section.text.lines().enumerate() {
        let score = weight(&held(terms, query::words(line).iter()), weights);
        if score > best.0 || (at > 0 && best.1 == 0 && score > 0.0) {
            best = (score, at, line);
        }
    }
    Passage {
        section: section.id.clone(),
        file: section.file.clone(),
        line: section.line + u32::try_from(best.1).unwrap_or_default(),
        text: excerpt(best.2.trim(), terms),
    }
}

/// `line`, or when it is long, the part of it around the first of `terms`.
fn excerpt(line: &str, terms: &[String]) -> String {
    let length = line.chars().count();
    if length <= EXCERPT {
        return line.to_owned();
    }
    let mut before = 0;
    for word in line.split_inclusive(' ') {
        if held(terms, query::words(word).iter()).contains(&true) {
            break;
        }
        before += word.chars().count();
    }
    let start = before.saturating_sub(EXCERPT / 4).min(length - EXCERPT);
    let cut: String = line.chars().skip(start).take(EXCERPT).collect();
    let head = if start > 0 { "…" } else { "" };
    let tail = if start + EXCERPT < length { "…" } else { "" };
    format!("{head}{}{tail}", cut.trim())
}

#[cfg(test)]
mod tests {
    use super::{EXCERPT, excerpt};

    #[test]
    fn a_long_line_is_cut_around_the_first_word_found() {
        let line = format!(
            "{}the key rotates weekly {}",
            "a ".repeat(300),
            "b ".repeat(300)
        );
        let cut = excerpt(line.trim(), &["rotates".to_owned()]);
        assert!(cut.contains("the key rotates weekly"), "{cut}");
        assert!(cut.starts_with('…') && cut.ends_with('…'), "{cut}");
        assert!(cut.chars().count() <= EXCERPT + 2, "{cut}");
    }
}
