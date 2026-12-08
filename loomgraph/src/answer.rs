//! The answers of `query`, `explain`, `path` and `impact`, worded the same on the
//! command line and through the MCP server.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use crate::graph::{Edge, Graph, Node, Via};
use crate::lookup::{self, Found, Impact, Link, Reached, Route, Step, find, path};
use crate::passages::{self, Passage};
use crate::query::{Answer, Options, query};
use crate::source::Source;

/// Why a name gave no answer. The message lists the nodes to choose from.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// The name fits several nodes.
    Ambiguous(String),
    /// The name fits none.
    Missing(String),
}

impl Failure {
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Failure::Ambiguous(m) | Failure::Missing(m) => m,
        }
    }
}

/// What the agent is told of a build that left `n` files unread, to follow
/// a subject: it never sees a build's stderr, and "no node is named" would
/// be all it hears of a file that was never parsed.
#[must_use]
pub fn left_unread(n: usize) -> Option<String> {
    let files = if n == 1 {
        "1 file".to_owned()
    } else {
        format!("{n} files")
    };
    (n > 0).then(|| {
        format!(
            "left {files} unread (over 1 MiB, not UTF-8 or can't be opened): \
             loomgraph-out/unread lists them."
        )
    })
}

/// An answer, which may say that nothing was found.
pub struct Reply {
    pub text: String,
    /// The question matched a node, or the path exists.
    pub found: bool,
}

/// `query`: the part of the graph that answers `question`, and the sections
/// of the documents under `root` whose text does; JSON is whole, text keeps
/// to the budget. `shown` names the graph in the text. A graph given as a
/// file has no `root`: the files it was built from may be gone.
#[must_use]
pub fn ask(
    graph: &Graph,
    root: Option<&Path>,
    question: &str,
    options: Options,
    shown: &str,
    json: bool,
) -> Reply {
    let answer = query(graph, question, options);
    let passages = root.map_or_else(Vec::new, |root| passages::find(root, graph, question));
    let text = if json {
        render_json(graph, &answer, &passages)
    } else {
        render(graph, &answer, shown, options.budget) + &render_passages(&passages)
    };
    Reply {
        text,
        found: !answer.seeds.is_empty() || !passages.is_empty(),
    }
}

/// The passages, a line each, after the nodes and edges.
fn render_passages(passages: &[Passage]) -> String {
    if passages.is_empty() {
        return String::new();
    }
    let mut text = "\nText of the documents that answers best:\n".to_owned();
    for p in passages {
        let _ = writeln!(text, "TEXT {} L{}: {}", p.section, p.line, p.text);
    }
    text
}

/// `explain`: the node `name` points at, its code and every edge it has.
/// The code is read from the files under `root`; a graph given as a file has
/// none.
///
/// # Errors
/// `name` fits several nodes or none.
pub fn explain(
    graph: &Graph,
    root: Option<&Path>,
    name: &str,
    budget: usize,
    shown: &str,
    json: bool,
) -> Result<String, Failure> {
    let at = one(graph, name)?;
    Ok(if json {
        render_explain_json(graph, root, at)
    } else {
        render_explain(graph, root, at, shown, budget)
    })
}

/// `path`: the shortest chain of edges from the node `from` names to the
/// one `to` names.
///
/// # Errors
/// A name fits several nodes or none, or both name the same node.
pub fn route(
    graph: &Graph,
    from: &str,
    to: &str,
    shown: &str,
    json: bool,
) -> Result<Reply, Failure> {
    let (a, b) = (one(graph, from)?, one(graph, to)?);
    if a == b {
        return Err(Failure::Ambiguous(format!(
            "`{from}` and `{to}` both name {}; name two different nodes",
            graph.nodes[a].id
        )));
    }
    let found = path(graph, a, b);
    let text = if json {
        render_path_json(graph, found.as_ref())
    } else {
        render_path(graph, found.as_ref(), (from, to), shown)
    };
    Ok(Reply {
        text,
        found: found.is_some(),
    })
}

/// `impact`: what a change to the node `name` points at would touch, the
/// code up to `depth` steps away named and the rest counted.
///
/// # Errors
/// `name` fits several nodes or none.
pub fn impact(
    graph: &Graph,
    name: &str,
    options: Options,
    shown: &str,
    json: bool,
) -> Result<String, Failure> {
    let at = one(graph, name)?;
    let impact = lookup::impact(graph, at);
    Ok(if json {
        render_impact_json(graph, at, &impact)
    } else {
        render_impact(graph, at, &impact, shown, options)
    })
}

/// The one node `name` points at, or why there isn't one.
fn one(graph: &Graph, name: &str) -> Result<usize, Failure> {
    let listing = |nodes: &[usize]| -> String {
        let mut text = String::new();
        for &i in nodes.iter().take(20) {
            text.push_str("\n  ");
            text.push_str(&describe(&graph.nodes[i]));
        }
        if nodes.len() > 20 {
            let _ = write!(text, "\n  ... and {} more", nodes.len() - 20);
        }
        text
    };
    match find(graph, name) {
        Found::One(i) => Ok(i),
        Found::Many(nodes) => Err(Failure::Ambiguous(format!(
            "`{name}` fits {} nodes; name one by its id or a longer end of it:{}",
            nodes.len(),
            listing(&nodes)
        ))),
        Found::None(close) if close.is_empty() => {
            Err(Failure::Missing(format!("no node is named `{name}`")))
        }
        Found::None(close) => Err(Failure::Missing(format!(
            "no node is named `{name}`. Close names:{}",
            listing(&close)
        ))),
    }
}

/// `id (kind, L12)`.
#[must_use]
fn describe(node: &Node) -> String {
    match (node.file.is_empty(), node.line) {
        (true, _) | (false, 0) => format!("{} ({})", node.id, node.kind),
        (false, line) => format!("{} ({}, L{line})", node.id, node.kind),
    }
}

/// `Graph: path (12 nodes, 30 edges)`, the first line of every answer.
fn header(graph: &Graph, graph_name: &str) -> String {
    format!(
        "Graph: {graph_name} ({} nodes, {} edges)",
        graph.nodes.len(),
        graph.edges.len()
    )
}

/// ` (via type)` after an edge that rests on something, else nothing.
fn via(edge: &Edge) -> String {
    edge.via
        .map_or_else(String::new, |v| format!(" (via {})", v.name()))
}

/// The edges between shown nodes, those touching a seed first.
fn shown_edges<'g>(graph: &'g Graph, shown: &[usize], seeds: &[usize]) -> Vec<&'g Edge> {
    let ids: HashSet<&str> = shown.iter().map(|&i| graph.nodes[i].id.as_str()).collect();
    let seed_ids: BTreeSet<&str> = seeds.iter().map(|&i| graph.nodes[i].id.as_str()).collect();
    let mut edges: Vec<&Edge> = graph
        .edges
        .iter()
        .filter(|e| ids.contains(e.source.as_str()) && ids.contains(e.target.as_str()))
        .collect();
    edges.sort_by_key(|e| {
        !(seed_ids.contains(e.source.as_str()) || seed_ids.contains(e.target.as_str()))
    });
    edges
}

/// Says what `via` means, for an answer that shows one.
const VIA_LEGEND: &str = "A link's `via` is what it rests on, most certain first: type (of the value), path (a written qualifier), import, file, imported-file, folder, tree (the one definition by that name there).\n";

/// The answer as text for an agent, cut to about `budget` tokens. Nodes come
/// first, best first, then the edges between them.
#[must_use]
fn render(graph: &Graph, answer: &Answer, graph_name: &str, budget: usize) -> String {
    let chars = budget.saturating_mul(3);
    let mut header = header(graph, graph_name);
    if answer.seeds.is_empty() {
        let _ = write!(
            header,
            "\nNo node matches the question. Name a function, type or file as it is spelled in the code."
        );
        return header + "\n";
    }
    let mut seeds: Vec<&str> = vec![];
    for &i in &answer.seeds {
        let label = graph.nodes[i].label.as_str();
        if !seeds.contains(&label) {
            seeds.push(label);
        }
    }
    let _ = write!(
        header,
        " | Matched: {} | Seeds: {} | {} nodes found",
        answer.terms.join(", "),
        seeds.join(", "),
        answer.found.len()
    );
    let mut body = String::new();
    let mut shown = vec![];
    // Nodes take at most two thirds, so the edges between them still show.
    let node_chars = chars / 3 * 2;
    for &i in &answer.found {
        let line = format!("NODE {}", describe(&graph.nodes[i]));
        if !shown.is_empty() && body.len() + line.len() + 1 > node_chars {
            break;
        }
        body.push_str(&line);
        body.push('\n');
        shown.push(i);
    }
    let mut edges_cut = 0;
    let mut via_shown = false;
    let edges = shown_edges(graph, &shown, &answer.seeds);
    for (n, e) in edges.iter().enumerate() {
        let via = via(e);
        let line = format!("EDGE {} --{}--> {}{via}\n", e.source, e.relation, e.target);
        if body.len() + line.len() > chars {
            edges_cut = edges.len() - n;
            break;
        }
        via_shown |= e.via.is_some();
        body.push_str(&line);
    }
    let cut = answer.found.len() - shown.len();
    if cut > 0 || edges_cut > 0 {
        let _ = write!(
            header,
            "\nShowing {} nodes; {cut} nodes and {edges_cut} edges cut by the budget of ~{budget} tokens; a larger budget shows more.",
            shown.len()
        );
    }
    if via_shown {
        header.push('\n');
        header.push_str(VIA_LEGEND.trim_end());
    }
    format!("{header}\n\n{body}")
}

#[derive(Serialize)]
struct JsonAnswer<'g> {
    terms: &'g [String],
    seeds: Vec<&'g str>,
    nodes: Vec<&'g Node>,
    edges: Vec<&'g Edge>,
    passages: &'g [Passage],
}

/// The whole answer as JSON, with no budget.
#[must_use]
fn render_json(graph: &Graph, answer: &Answer, passages: &[Passage]) -> String {
    let nodes: Vec<&Node> = answer.found.iter().map(|&i| &graph.nodes[i]).collect();
    let json = JsonAnswer {
        terms: &answer.terms,
        seeds: answer
            .seeds
            .iter()
            .map(|&i| graph.nodes[i].id.as_str())
            .collect(),
        edges: shown_edges(graph, &answer.found, &answer.seeds),
        nodes,
        passages,
    };
    serde_json::to_string_pretty(&json).unwrap_or_default() + "\n"
}

fn link_line(graph: &Graph, link: &Link) -> String {
    let arrow = if link.out { "-->" } else { "<--" };
    let mut text = format!("  {arrow} {}", describe(&graph.nodes[link.other]));
    if link.edge.line > 0 {
        let _ = write!(text, " at {}:{}", link.edge.file, link.edge.line);
    }
    text.push_str(&via(link.edge));
    text.push('\n');
    text
}

/// `... 40 more in 3 files: a.rs (30), b.rs (8), c.rs (2)`
fn cut_line(graph: &Graph, cut: &[Line]) -> String {
    let mut per_file: HashMap<&str, usize> = HashMap::new();
    for line in cut {
        let node = &graph.nodes[line.node];
        let file = if node.file.is_empty() {
            &node.id
        } else {
            &node.file
        };
        *per_file.entry(file).or_default() += 1;
    }
    let mut files: Vec<(&str, usize)> = per_file.into_iter().collect();
    files.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let named: Vec<String> = files
        .iter()
        .take(5)
        .map(|(f, n)| format!("{f} ({n})"))
        .collect();
    let rest = files.len().saturating_sub(5);
    format!(
        "  ... {} more in {}: {}{}\n",
        cut.len(),
        if files.len() == 1 {
            "1 file".to_owned()
        } else {
            format!("{} files", files.len())
        },
        named.join(", "),
        if rest > 0 {
            format!(", and {rest} more files")
        } else {
            String::new()
        }
    )
}

/// A line of an answer and the node it is about.
struct Line {
    text: String,
    node: usize,
}

/// Adds the groups to `out`, which grows to about `budget` tokens. Each
/// group gets a fair share of what is left, so a node called from hundreds
/// of places still shows what it calls; what a group can't show is counted
/// by file.
fn push_groups(graph: &Graph, out: &mut String, budget: usize, groups: &[(String, Vec<Line>)]) {
    let mut left = budget.saturating_mul(3).saturating_sub(out.len());
    for (n, (title, lines)) in groups.iter().enumerate() {
        let share = left / (groups.len() - n);
        let mut text = format!("\n{title} ({}):\n", lines.len());
        let mut shown = 0;
        for line in lines {
            if shown >= 3 && text.len() + line.text.len() > share {
                break;
            }
            text.push_str(&line.text);
            shown += 1;
        }
        if shown < lines.len() {
            text.push_str(&cut_line(graph, &lines[shown..]));
        }
        left = left.saturating_sub(text.len());
        out.push_str(&text);
    }
}

/// The node, its code and its edges as text for an agent, cut to about
/// `budget` tokens. The code takes what the edges leave, and half when they
/// would leave less.
#[must_use]
fn render_explain(
    graph: &Graph,
    root: Option<&Path>,
    at: usize,
    graph_name: &str,
    budget: usize,
) -> String {
    let groups = lookup::explain(graph, at);
    let mut out = header(graph, graph_name) + "\n";
    let _ = writeln!(out, "NODE {}", describe(&graph.nodes[at]));
    if !graph.nodes[at].summary.is_empty() {
        let _ = writeln!(out, "  {}", graph.nodes[at].summary);
    }
    let via_shown = groups
        .iter()
        .flat_map(|(_, l)| l)
        .any(|l| l.edge.via.is_some());
    let source = root.and_then(|root| Source::read(root, &graph.nodes[at]));
    let groups: Vec<(String, Vec<Line>)> = groups
        .into_iter()
        .map(|(title, links)| {
            let lines = links
                .iter()
                .map(|link| Line {
                    text: link_line(graph, link),
                    node: link.other,
                })
                .collect();
            (title, lines)
        })
        .collect();
    if groups.is_empty() {
        out.push_str("No edges.\n");
    } else {
        let counts: Vec<String> = groups
            .iter()
            .map(|(title, lines)| format!("{} {}", title.to_lowercase(), lines.len()))
            .collect();
        let _ = writeln!(out, "Edges: {}", counts.join(", "));
        if via_shown {
            out.push_str(VIA_LEGEND);
        }
    }
    if let Some(source) = source {
        let left = budget.saturating_mul(3).saturating_sub(out.len());
        let edges: usize = groups
            .iter()
            .flat_map(|(title, lines)| {
                std::iter::once(title.len() + 12).chain(lines.iter().map(|l| l.text.len()))
            })
            .sum();
        let code = source.render(
            &graph.nodes[at].file,
            left.saturating_sub(edges).max(left / 2),
        );
        if !code.is_empty() {
            out.push_str("\nCode:\n");
            out.push_str(&code);
        }
    }
    push_groups(graph, &mut out, budget, &groups);
    out
}

/// What the graph can't see of a change, said in every answer that lists
/// code: an agent must not take the list for all there is.
const IMPACT_LIMITS: &str = "A use the graph couldn't resolve is not here, nor is a type that code only names: before a change that breaks callers, search for the name too.\n";

/// `1 step`, `2 steps`.
fn steps(n: usize) -> String {
    if n == 1 {
        "1 step".to_owned()
    } else {
        format!("{n} steps")
    }
}

/// `  <-- id (kind, L12) calls Store::save at src/lib.rs:9 (via type)`
fn reached_line(graph: &Graph, r: &Reached) -> String {
    let mut text = format!(
        "  <-- {} {} {}",
        describe(&graph.nodes[r.node]),
        r.edge.relation,
        graph.nodes[r.uses].label
    );
    if r.edge.line > 0 {
        let _ = write!(text, " at {}:{}", r.edge.file, r.edge.line);
    }
    text.push_str(&via(r.edge));
    text
}

/// What a change would touch as text for an agent, cut to about the budget:
/// the code by its distance, then the tests, nearest first, then the
/// documents.
#[must_use]
fn render_impact(
    graph: &Graph,
    at: usize,
    impact: &Impact,
    graph_name: &str,
    options: Options,
) -> String {
    let mut out = header(graph, graph_name) + "\n";
    let _ = writeln!(out, "NODE {}", describe(&graph.nodes[at]));
    let (tests, code): (Vec<&Reached>, Vec<&Reached>) = impact.reached.iter().partition(|r| r.test);
    let _ = writeln!(
        out,
        "A change here may touch: code {}, tests {}, documents {}.",
        code.len(),
        tests.len(),
        impact.documents.len()
    );
    out.push_str(IMPACT_LIMITS);
    if impact.reached.iter().any(|r| r.edge.via.is_some()) {
        out.push_str(VIA_LEGEND);
    }
    let mut groups: Vec<(String, Vec<Line>)> = vec![];
    let mut further = vec![];
    for r in code {
        if r.steps > options.depth {
            further.push(Line {
                text: String::new(),
                node: r.node,
            });
            continue;
        }
        let title = format!("{} away", steps(r.steps));
        let line = Line {
            text: reached_line(graph, r) + "\n",
            node: r.node,
        };
        match groups.last_mut() {
            Some((last, lines)) if *last == title => lines.push(line),
            _ => groups.push((title, vec![line])),
        }
    }
    if !tests.is_empty() {
        let lines = tests
            .iter()
            .map(|r| Line {
                text: format!("{}, {} away\n", reached_line(graph, r), steps(r.steps)),
                node: r.node,
            })
            .collect();
        groups.push(("Tests that reach it".to_owned(), lines));
    }
    if !impact.documents.is_empty() {
        let lines = impact
            .documents
            .iter()
            .map(|link| Line {
                text: link_line(graph, link),
                node: link.other,
            })
            .collect();
        groups.push(("Documents that name it".to_owned(), lines));
    }
    push_groups(graph, &mut out, options.budget, &groups);
    if !further.is_empty() {
        let _ = write!(
            out,
            "\nCode further than {}; a larger depth names it:\n{}",
            steps(options.depth),
            cut_line(graph, &further)
        );
    }
    out
}

/// Everything a change would touch as JSON, with no depth and no budget.
#[must_use]
fn render_impact_json(graph: &Graph, at: usize, impact: &Impact) -> String {
    #[derive(Serialize)]
    struct Json<'g> {
        node: &'g Node,
        reached: Vec<JsonReached<'g>>,
        documents: Vec<JsonLink<'g>>,
    }
    #[derive(Serialize)]
    struct JsonReached<'g> {
        steps: usize,
        test: bool,
        /// The id of the node it uses.
        uses: &'g str,
        #[serde(flatten)]
        link: JsonLink<'g>,
    }
    let json = Json {
        node: &graph.nodes[at],
        reached: impact
            .reached
            .iter()
            .map(|r| JsonReached {
                steps: r.steps,
                test: r.test,
                uses: &graph.nodes[r.uses].id,
                link: json_link(graph, r.edge, r.node, false),
            })
            .collect(),
        documents: impact
            .documents
            .iter()
            .map(|l| json_link(graph, l.edge, l.other, l.out))
            .collect(),
    };
    serde_json::to_string_pretty(&json).unwrap_or_default() + "\n"
}

#[derive(Serialize)]
struct JsonLink<'g> {
    relation: &'g str,
    direction: &'static str,
    node: &'g Node,
    #[serde(skip_serializing_if = "str::is_empty")]
    file: &'g str,
    #[serde(skip_serializing_if = "is_zero")]
    line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    via: Option<Via>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn json_link<'g>(graph: &'g Graph, edge: &'g Edge, node: usize, out: bool) -> JsonLink<'g> {
    JsonLink {
        relation: &edge.relation,
        direction: if out { "out" } else { "in" },
        node: &graph.nodes[node],
        file: &edge.file,
        line: edge.line,
        via: edge.via,
    }
}

/// The node, its code and all its edges as JSON, with no budget.
#[must_use]
fn render_explain_json(graph: &Graph, root: Option<&Path>, at: usize) -> String {
    #[derive(Serialize)]
    struct Json<'g> {
        node: &'g Node,
        #[serde(skip_serializing_if = "Option::is_none")]
        code: Option<String>,
        edges: Vec<JsonLink<'g>>,
    }
    let edges = lookup::explain(graph, at)
        .into_iter()
        .flat_map(|(_, links)| links)
        .map(|l| json_link(graph, l.edge, l.other, l.out))
        .collect();
    let json = Json {
        node: &graph.nodes[at],
        code: root
            .and_then(|root| Source::read(root, &graph.nodes[at]))
            .map(|source| source.text()),
        edges,
    };
    serde_json::to_string_pretty(&json).unwrap_or_default() + "\n"
}

fn step_line(graph: &Graph, step: &Step) -> String {
    let node = describe(&graph.nodes[step.node]);
    let Some(edge) = step.edge else {
        return format!("  {node}\n");
    };
    let arrow = if step.forward {
        format!("--{}-->", edge.relation)
    } else {
        format!("<--{}--", edge.relation)
    };
    let place = if edge.line > 0 {
        format!(" at {}:{}", edge.file, edge.line)
    } else {
        String::new()
    };
    format!("  {arrow} {node}{place}{}\n", via(edge))
}

/// The path as text for an agent.
#[must_use]
fn render_path(
    graph: &Graph,
    route: Option<&Route>,
    names: (&str, &str),
    graph_name: &str,
) -> String {
    let mut out = header(graph, graph_name) + "\n";
    let Some(route) = route else {
        let _ = writeln!(
            out,
            "No path from `{}` to `{}`, even ignoring the edges' direction.",
            names.0, names.1
        );
        return out;
    };
    let steps = route.steps.len() - 1;
    if route.follows_direction {
        let _ = writeln!(out, "Path, {steps} steps:");
    } else {
        let _ = writeln!(
            out,
            "No path follows the edges' direction; ignoring it, {steps} steps:"
        );
    }
    for step in &route.steps {
        out.push_str(&step_line(graph, step));
    }
    out
}

/// The path as JSON.
#[must_use]
fn render_path_json(graph: &Graph, route: Option<&Route>) -> String {
    #[derive(Serialize)]
    struct Json<'g> {
        found: bool,
        follows_direction: bool,
        start: Option<&'g Node>,
        steps: Vec<JsonLink<'g>>,
    }
    let json = Json {
        found: route.is_some(),
        follows_direction: route.is_some_and(|r| r.follows_direction),
        start: route.map(|r| &graph.nodes[r.steps[0].node]),
        steps: route.map_or_default(|r| {
            r.steps
                .iter()
                .filter_map(|s| Some(json_link(graph, s.edge?, s.node, s.forward)))
                .collect()
        }),
    };
    serde_json::to_string_pretty(&json).unwrap_or_default() + "\n"
}
