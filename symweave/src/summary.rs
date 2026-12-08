//! The first sentence of what is written about a definition, which
//! `explain` shows under its node.

/// A longer sentence is cut, in characters.
const LONGEST: usize = 160;

/// A full stop after one of these doesn't end a sentence.
const ABBREVIATIONS: &[&str] = &["e.g.", "i.e.", "cf.", "vs."];

/// The first sentence of the comments above a definition, given in the
/// order they are written.
pub(crate) fn of_comments(comments: &[&str]) -> String {
    let lines: Vec<&str> = comments
        .iter()
        .flat_map(|c| c.lines())
        .filter(|line| !line.trim_start().starts_with("//go:"))
        .map(bare)
        .collect();
    let text = lines.join("\n");
    match text.split_once("<summary>") {
        // C# and other .NET languages write XML.
        Some((_, rest)) => {
            let inner = rest.split("</summary>").next().unwrap_or_default();
            first_sentence(&without_xml(inner))
        }
        None => first_sentence(&text),
    }
}

/// The first sentence of a Python docstring, its quotes included.
pub(crate) fn of_docstring(text: &str) -> String {
    let text = text.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let inner = ["\"\"\"", "'''", "\"", "'"]
        .iter()
        .find_map(|q| text.strip_prefix(q)?.strip_suffix(q))
        .unwrap_or(text);
    first_sentence(inner)
}

/// A line of a comment without the marks that make it one. Each kind of
/// mark goes once, so what the text itself starts or ends with stays.
fn bare(line: &str) -> &str {
    let line = line.trim();
    let line = line
        .strip_suffix("*/")
        .map(|l| l.trim_end_matches('*'))
        .or_else(|| line.strip_suffix("#>"))
        .unwrap_or(line);
    let rest = if let Some(rest) = line.strip_prefix("/*") {
        rest.trim_start_matches(['*', '!'])
    } else if line.starts_with("//") {
        line.trim_start_matches('/')
    } else if let Some(rest) = line.strip_prefix("<#") {
        rest
    } else if line.starts_with("--") {
        let rest = line.trim_start_matches('-');
        rest.strip_prefix("[[").unwrap_or(rest)
    } else if line.starts_with('#') {
        line.trim_start_matches('#')
    } else {
        // The star a block comment's lines start with, not `*args`.
        match line.strip_prefix('*') {
            Some(rest) if rest.is_empty() || rest.starts_with([' ', '\t', '*']) => rest,
            _ => line,
        }
    };
    rest.trim()
}

/// `text` with each XML tag replaced by what it refers to, as in
/// `<see cref="Order"/>`, or by nothing.
fn without_xml(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        let (before, tag) = rest.split_at(at);
        out.push_str(before);
        let is_tag = tag[1..].starts_with(|c: char| c == '/' || c.is_ascii_alphabetic());
        if let Some(end) = tag.find('>').filter(|_| is_tag) {
            out.push_str(tag[..end].split('"').nth(1).unwrap_or_default());
            rest = &tag[end + 1..];
        } else {
            out.push('<');
            rest = &tag[1..];
        }
    }
    out + rest
}

/// `{@link Order}` and `{@code null}` of Javadoc and `JSDoc` as `Order` and
/// `null`.
fn without_inline_tags(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, tag)) = rest.split_once("{@") {
        out.push_str(before);
        let Some((inner, after)) = tag.split_once('}') else {
            out.push_str("{@");
            rest = tag;
            continue;
        };
        out.push_str(inner.split_once(' ').map_or("", |(_, said)| said.trim()));
        rest = after;
    }
    out + rest
}

/// The first sentence of the first paragraph of `text`. A tag such as
/// `@param` ends the description; `@brief` starts it. A line with no letter
/// or digit, as a rule of dashes is, counts as blank.
fn first_sentence(text: &str) -> String {
    let mut joined = String::new();
    for line in text.lines() {
        let mut line = line.trim();
        if let Some(rest) = ["@brief", "\\brief"]
            .iter()
            .find_map(|tag| line.strip_prefix(tag))
        {
            line = rest.trim();
        } else if line.starts_with('@') || line.starts_with("```") {
            break;
        }
        if !line.contains(char::is_alphanumeric) {
            if joined.is_empty() {
                continue;
            }
            break;
        }
        if !joined.is_empty() {
            joined.push(' ');
        }
        joined.push_str(line);
    }
    let joined = without_inline_tags(&joined);
    let sentence = &joined[..sentence_end(&joined)];
    if sentence.chars().count() <= LONGEST {
        return sentence.to_owned();
    }
    let mut cut: String = sentence.chars().take(LONGEST - 1).collect();
    cut.push('…');
    cut
}

/// Where the first sentence of `text` ends: after a full stop, a question
/// or an exclamation mark with a space and no lower-case letter after it.
fn sentence_end(text: &str) -> usize {
    text.match_indices(['.', '!', '?'])
        .map(|(at, _)| at + 1)
        .find(|&end| {
            let mut after = text[end..].chars();
            let last = text[..end].rsplit([' ', '(']).next().unwrap_or_default();
            after.next() == Some(' ')
                && !after.next().is_some_and(char::is_lowercase)
                && !ABBREVIATIONS.contains(&last)
        })
        .unwrap_or(text.len())
}
