//! Answers about nodes named outright: `explain` shows one node and every
//! edge it has, `path` the shortest chain of edges from one node to another,
//! `impact` what a change to a node would touch.

use std::collections::{BTreeMap, HashSet, VecDeque};

use crate::graph::{Edge, Graph, Node};
use crate::query::{self, Options, hub_limit, is_test};

/// What a name given on the command line points at.
#[derive(Debug, PartialEq, Eq)]
pub enum Found {
    One(usize),
    /// Several nodes fit equally well, in the graph's order.
    Many(Vec<usize>),
    /// Nothing fits; these nodes have a close name, best first.
    None(Vec<usize>),
}

/// Finds the node a name points at, trying in turn its id
/// (`src/store.rs::Store::save`), its label (`Store::save`, `main.rs`), the
/// end of its id after a `/` or `::` (`store.rs::Store::save`, `save`), and a
/// name qualified as code spells it (`Store.save`, `store::save`,
/// `tax.Rate`). The first of these that fits
/// any node decides; when it fits several, the name is ambiguous. Case
/// counts, unless nothing fits with it.
#[must_use]
pub fn find(graph: &Graph, name: &str) -> Found {
    let name = name.trim().trim_end_matches("()");
    if name.is_empty() {
        return Found::None(vec![]);
    }
    if let Some(i) = graph
        .nodes
        .iter()
        .position(|n| n.id == name || n.id.strip_suffix('/') == Some(name))
    {
        return Found::One(i);
    }
    for fold in [false, true] {
        let tiers: [&dyn Fn(&Node) -> bool; 3] = [
            &|n| same(&n.label, name, fold),
            &|n| ends_with(&n.id, name, fold),
            &|n| qualified(n, name, fold),
        ];
        for fits in tiers {
            let hits: Vec<usize> = (0..graph.nodes.len())
                .filter(|&i| fits(&graph.nodes[i]))
                .collect();
            match hits.as_slice() {
                [] => {}
                [one] => return Found::One(*one),
                _ => return Found::Many(hits),
            }
        }
    }
    let close = query::query(graph, name, Options::default());
    Found::None(close.seeds.into_iter().take(5).collect())
}

pub(crate) fn same(a: &str, b: &str, fold: bool) -> bool {
    if fold {
        a.chars()
            .flat_map(char::to_lowercase)
            .eq(b.chars().flat_map(char::to_lowercase))
    } else {
        a == b
    }
}

/// `id` ends with `name` right after a `/` or a `::`.
pub(crate) fn ends_with(id: &str, name: &str, fold: bool) -> bool {
    let Some(at) = id.len().checked_sub(name.len()) else {
        return false;
    };
    if at == 0 || !id.is_char_boundary(at) {
        return false;
    }
    let (head, tail) = id.split_at(at);
    same(tail, name, fold) && (head.ends_with('/') || head.ends_with("::"))
}

/// A name qualified the way code names it from elsewhere: by its owner with
/// a dot (`Store.save`), or by its file or a folder above the file, as in
/// Rust's `flags::parse`, a crate's `shop_tax::rate` (the folder
/// `shop-tax`) and Go's `tax.Rate`.
pub(crate) fn qualified(node: &Node, name: &str, fold: bool) -> bool {
    let Some((qualifier, last)) = name.rsplit_once("::").or_else(|| name.rsplit_once('.')) else {
        return false;
    };
    if matches!(node.kind.as_str(), "file" | "section") || qualifier.is_empty() || last.is_empty() {
        return false;
    }
    if name.contains('.') && ends_with(&node.id, &name.replace('.', "::"), fold) {
        return true;
    }
    let own = node.label.rsplit("::").next().unwrap_or_default();
    let qualifier = qualifier
        .rsplit(['.', ':'])
        .next()
        .unwrap_or_default()
        .replace('-', "_");
    let mut parts = node.file.rsplit('/');
    let stem = parts
        .next()
        .and_then(|f| f.split('.').next())
        .unwrap_or_default();
    same(own, last, fold)
        && std::iter::once(stem)
            .chain(parts)
            .any(|part| same(&part.replace('-', "_"), &qualifier, fold))
}

/// One edge of a node, seen from that node.
#[derive(Debug, Clone, Copy)]
pub struct Link<'g> {
    pub edge: &'g Edge,
    /// The node at the other end.
    pub other: usize,
    /// The edge leaves the node.
    pub out: bool,
}

/// The edge groups of `explain`, in the order shown: what places the node
/// first, what it contains last, since a file contains a great deal.
const GROUPS: &[(&str, bool, &str)] = &[
    ("contains", false, "Contained in"),
    ("calls", true, "Calls"),
    ("calls", false, "Called by"),
    ("references", true, "References"),
    ("references", false, "Referenced by"),
    ("implements", true, "Implements"),
    ("implements", false, "Implemented by"),
    ("inherits", true, "Inherits from"),
    ("inherits", false, "Inherited by"),
    ("imports", true, "Imports"),
    ("imports", false, "Imported by"),
    ("runs", true, "Runs"),
    ("runs", false, "Run by"),
    ("links", true, "Links to"),
    ("links", false, "Linked from"),
    ("mentions", true, "Mentions"),
    ("mentions", false, "Mentioned in"),
    ("about", true, "About, by a model"),
    ("about", false, "Described by, says a model"),
    ("contains", true, "Contains"),
];

/// Every edge of the node at `at`, grouped as `explain` shows them, each
/// group sorted by the other end's id.
#[must_use]
pub fn explain(graph: &Graph, at: usize) -> Vec<(String, Vec<Link<'_>>)> {
    let index = graph.index();
    let id = graph.nodes[at].id.as_str();
    let mut groups: BTreeMap<(usize, String, bool), Vec<Link>> = BTreeMap::new();
    for edge in &graph.edges {
        let (out, other) = if edge.source == id {
            (true, edge.target.as_str())
        } else if edge.target == id {
            (false, edge.source.as_str())
        } else {
            continue;
        };
        let Some(&other) = index.get(other) else {
            continue;
        };
        let rank = GROUPS
            .iter()
            .position(|(r, o, _)| *r == edge.relation && *o == out)
            .unwrap_or(GROUPS.len());
        groups
            .entry((rank, edge.relation.clone(), out))
            .or_default()
            .push(Link { edge, other, out });
    }
    groups
        .into_iter()
        .map(|((rank, relation, out), mut links)| {
            links.sort_by(|a, b| graph.nodes[a.other].id.cmp(&graph.nodes[b.other].id));
            let title = GROUPS.get(rank).map_or_else(
                || format!("{relation} ({})", if out { "out" } else { "in" }),
                |(_, _, t)| (*t).to_owned(),
            );
            (title, links)
        })
        .collect()
}

/// One step of a path: the node reached and the edge taken to it.
#[derive(Debug, Clone, Copy)]
pub struct Step<'g> {
    pub node: usize,
    /// `None` for the first node.
    pub edge: Option<&'g Edge>,
    /// The edge was taken from its source to its target.
    pub forward: bool,
}

#[derive(Debug)]
pub struct Route<'g> {
    pub steps: Vec<Step<'g>>,
    /// Every edge was taken forward, except a `contains` taken back up from
    /// a definition to what holds it.
    pub follows_direction: bool,
}

/// The links by which one piece of code uses another. A chain of them says
/// how two definitions connect; that a file holds both, or imports the
/// other's file, says only that they may.
const USES: &[&str] = &["calls", "references", "implements", "inherits", "runs"];

/// How many steps away `impact` names the code, unless asked otherwise.
pub const IMPACT_DEPTH: usize = 3;

/// One node a change would touch.
#[derive(Debug, Clone, Copy)]
pub struct Reached<'g> {
    pub node: usize,
    /// How many uses away from the changed node it is, from 1.
    pub steps: usize,
    /// The use that leads to it, and the node it uses.
    pub edge: &'g Edge,
    pub uses: usize,
    pub test: bool,
}

/// What a change to a node would touch.
#[derive(Debug)]
pub struct Impact<'g> {
    /// Nearest first, then by id.
    pub reached: Vec<Reached<'g>>,
    /// The sections and files of documents that name the node.
    pub documents: Vec<Link<'g>>,
}

/// What uses the node at `at`, what uses that, and so on: [`USES`] walked
/// against their direction, as far as they go. A change to a type or a file
/// is a change to what it holds, so the walk starts from all of it; a file
/// it declares as a module is another file. Who imports the node counts as
/// one step and is not walked on from: what the importing file does with it
/// is in its calls. Of several uses that lead to a node at the same
/// distance, the most certain is kept.
#[must_use]
pub fn impact(graph: &Graph, at: usize) -> Impact<'_> {
    let index = graph.index();
    let mut users: Vec<Vec<(usize, &Edge)>> = vec![vec![]; graph.nodes.len()];
    let mut holds: Vec<Vec<usize>> = vec![vec![]; graph.nodes.len()];
    for edge in &graph.edges {
        let (Some(&s), Some(&t)) = (
            index.get(edge.source.as_str()),
            index.get(edge.target.as_str()),
        ) else {
            continue;
        };
        if edge.relation == "contains" {
            holds[s].push(t);
        } else {
            users[t].push((s, edge));
        }
    }
    let package = graph.nodes[at].kind == "package";
    let mut changed = vec![at];
    let mut seen = HashSet::from([at]);
    let mut next = 0;
    while let Some(&n) = changed.get(next) {
        next += 1;
        for &held in &holds[n] {
            if (package || graph.nodes[held].kind != "file") && seen.insert(held) {
                changed.push(held);
            }
        }
    }

    let mut documents: BTreeMap<&str, Link> = BTreeMap::new();
    for &n in &changed {
        for &(s, edge) in &users[n] {
            if matches!(edge.relation.as_str(), "mentions" | "links") && !seen.contains(&s) {
                documents.entry(&graph.nodes[s].id).or_insert(Link {
                    edge,
                    other: s,
                    out: false,
                });
            }
        }
    }

    let mut reached: Vec<Reached> = vec![];
    let mut level = changed;
    let mut steps = 0;
    while !level.is_empty() {
        steps += 1;
        let mut found: BTreeMap<&str, Reached> = BTreeMap::new();
        for &n in &level {
            for &(s, edge) in &users[n] {
                let relation = edge.relation.as_str();
                let import = steps == 1 && relation == "imports";
                if seen.contains(&s) || !(import || USES.contains(&relation)) {
                    continue;
                }
                let new = Reached {
                    node: s,
                    steps,
                    edge,
                    uses: n,
                    test: in_test(&graph.nodes[s]),
                };
                // An import says least, then the less certain link.
                let rank = |r: &Reached| (r.edge.relation == "imports", r.edge.via, r.uses);
                found
                    .entry(&graph.nodes[s].id)
                    .and_modify(|old| {
                        if rank(&new) < rank(old) {
                            *old = new;
                        }
                    })
                    .or_insert(new);
            }
        }
        // A file whose code is already here says nothing more by its import.
        let used_in: HashSet<&str> = found
            .values()
            .filter(|r| r.edge.relation != "imports")
            .map(|r| graph.nodes[r.node].file.as_str())
            .collect();
        level = vec![];
        for r in found.into_values() {
            if r.edge.relation != "imports" {
                seen.insert(r.node);
                level.push(r.node);
            } else if used_in.contains(graph.nodes[r.node].file.as_str()) {
                continue;
            } else {
                seen.insert(r.node);
            }
            reached.push(r);
        }
    }
    Impact {
        reached,
        documents: documents.into_values().collect(),
    }
}

/// A test, by its file or, as Rust keeps them beside the code, its module.
fn in_test(node: &Node) -> bool {
    is_test(&node.file) || node.id.contains("::tests::")
}

/// Which edges a search for a path may take.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ways {
    /// Only [`USES`], in their direction.
    Uses,
    /// Every edge in its direction, and from a definition up to its file.
    Directed,
    /// Every edge, either way, but not through a hub.
    Any,
}

/// The shortest path from one node to another. It first looks for a chain
/// of uses, such as calls, in their direction: two definitions of one file
/// are always two steps apart through the file, which would hide the calls
/// between them. Then it takes every edge in its direction, an import
/// included, and may also go from a
/// definition up to its file, since a definition is reached through what
/// holds it. If no such path exists, it looks again in any direction, but
/// then doesn't pass through a hub. It never passes through a module from
/// outside the tree: two files that import the same library aren't
/// connected by it. Of equally short paths it takes the first by id, so the
/// answer is the same on every run.
#[must_use]
pub fn path(graph: &Graph, from: usize, to: usize) -> Option<Route<'_>> {
    let index = graph.index();
    let ends: Vec<(usize, usize, &Edge)> = graph
        .edges
        .iter()
        .filter_map(|e| {
            Some((
                *index.get(e.source.as_str())?,
                *index.get(e.target.as_str())?,
                e,
            ))
        })
        .collect();
    let mut degree = vec![0; graph.nodes.len()];
    for &(s, t, _) in &ends {
        degree[s] += 1;
        degree[t] += 1;
    }
    let hub = hub_limit(&degree);
    for ways in [Ways::Uses, Ways::Directed, Ways::Any] {
        let follows_direction = ways != Ways::Any;
        let mut adjacent: Vec<Vec<Step>> = vec![vec![]; graph.nodes.len()];
        for &(s, t, edge) in &ends {
            let relation = edge.relation.as_str();
            if ways == Ways::Uses && !USES.contains(&relation) {
                continue;
            }
            adjacent[s].push(Step {
                node: t,
                edge: Some(edge),
                forward: true,
            });
            if !follows_direction || relation == "contains" {
                adjacent[t].push(Step {
                    node: s,
                    edge: Some(edge),
                    forward: false,
                });
            }
        }
        let passable = |n: usize| {
            let node = &graph.nodes[n];
            !(node.kind == "module" && node.file.is_empty())
                && (follows_direction || degree[n] < hub)
        };
        if let Some(steps) = walk(graph, &mut adjacent, from, to, passable) {
            return Some(Route {
                steps,
                follows_direction,
            });
        }
    }
    None
}

fn walk<'g>(
    graph: &Graph,
    adjacent: &mut [Vec<Step<'g>>],
    from: usize,
    to: usize,
    passable: impl Fn(usize) -> bool,
) -> Option<Vec<Step<'g>>> {
    for list in adjacent.iter_mut() {
        // By id, a forward edge before a backward one, then by relation.
        list.sort_by(|a, b| {
            graph.nodes[a.node]
                .id
                .cmp(&graph.nodes[b.node].id)
                .then(b.forward.cmp(&a.forward))
                .then(
                    a.edge
                        .map(|e| &e.relation)
                        .cmp(&b.edge.map(|e| &e.relation)),
                )
        });
    }
    let mut came: Vec<Option<Step>> = vec![None; graph.nodes.len()];
    let mut seen = vec![false; graph.nodes.len()];
    seen[from] = true;
    let mut queue = VecDeque::from([from]);
    while let Some(n) = queue.pop_front() {
        if n == to {
            let mut steps = vec![];
            let mut at = to;
            while let Some(step) = came[at] {
                steps.push(Step { node: at, ..step });
                at = step.node;
            }
            steps.push(Step {
                node: from,
                edge: None,
                forward: true,
            });
            steps.reverse();
            return Some(steps);
        }
        if n != from && !passable(n) {
            continue;
        }
        for step in &adjacent[n] {
            if !seen[step.node] {
                seen[step.node] = true;
                // Remember where the step came from in `node`; it is put
                // back to the node reached when the path is read out.
                came[step.node] = Some(Step { node: n, ..*step });
                queue.push_back(step.node);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::ends_with;

    #[test]
    fn a_name_ends_an_id_only_at_a_separator() {
        assert!(ends_with("src/store.rs::Store::save", "save", false));
        assert!(ends_with(
            "src/store.rs::Store::save",
            "store.rs::Store::save",
            false
        ));
        assert!(ends_with("src/main.rs", "main.rs", false));
        assert!(!ends_with("src/store.rs::Store::autosave", "save", false));
        assert!(!ends_with("save", "save", false));
    }
}
