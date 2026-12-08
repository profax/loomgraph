//! Reads of Go's package-level constants and variables: `limit` anywhere in
//! its package, `store.Max` from another.
//!
//! A query can't tell such a name from a local that hides it, so the file is
//! walked here with the names each scope declares. A name no scope around it
//! declares is the package's, an import's or the language's own; which, the
//! resolver finds out.

use std::collections::HashMap;

use tree_sitter::Node;

use crate::extract::{Code, Hit, text};

/// Adds the reads of the file at `root` to `hits`. A name an `=` gives a
/// value is written, not read; `n++` and `n += 1` read it first.
pub(crate) fn reads<'t>(root: Node<'t>, source: &Code<'t>, hits: &mut Vec<Hit<'t>>) {
    let mut walk = Walk {
        source,
        above: vec![],
        scopes: vec![],
        declared: HashMap::new(),
        literals: vec![],
        hits,
    };
    // With a cursor, not recursion: a file can nest deeper than the stack goes.
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        walk.enter(node);
        if cursor.goto_first_child() {
            walk.above.push(node);
            continue;
        }
        loop {
            walk.leave(cursor.node());
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
            walk.above.pop();
        }
    }
}

struct Walk<'a, 't> {
    source: &'a Code<'t>,
    /// The nodes around the one at hand, the innermost last.
    above: Vec<Node<'t>>,
    /// The names each open scope declares, the innermost last; none at the
    /// top of the file, where a name is the package's.
    scopes: Vec<Vec<&'a str>>,
    /// How many open scopes declare a name, for each that some scope does.
    declared: HashMap<&'a str, usize>,
    /// The type of each open `{…}` of a literal, where the file shows it.
    literals: Vec<Option<Node<'t>>>,
    hits: &'a mut Vec<Hit<'t>>,
}

impl<'t> Walk<'_, 't> {
    fn enter(&mut self, node: Node<'t>) {
        if is_scope(node) {
            self.scopes.push(vec![]);
        }
        match node.kind() {
            // Each case of `switch x := v.(type)` has an `x` of its own.
            "type_case" | "default_case" => {
                let alias = self
                    .around(0)
                    .filter(|s| s.kind() == "type_switch_statement")
                    .and_then(|s| s.child_by_field_name("alias"));
                self.declare_in(alias);
            }
            "literal_value" => {
                let ty = self.literal_type();
                self.literals.push(ty);
            }
            "type_identifier" => {
                let parent = self.around(0).map_or("", |p| p.kind());
                let named = matches!(parent, "type_spec" | "type_alias")
                    && self.around(0).and_then(|p| p.child_by_field_name("name")) == Some(node);
                if named {
                    self.declare(node);
                } else if parent == "type_elem"
                    && self.around(1).is_some_and(|a| a.kind() == "type_arguments")
                {
                    // `handlers[kind](x)` parses as a call with a type argument.
                    self.read(node, None, node);
                }
            }
            "identifier" if !self.names(node) => self.read(node, None, node),
            "selector_expression" => {
                if let Some(owner) = node
                    .child_by_field_name("operand")
                    .filter(|o| o.kind() == "identifier")
                    && let Some(field) = node.child_by_field_name("field")
                {
                    self.read(node, Some(owner), field);
                }
            }
            _ => {}
        }
    }

    /// A declaration counts once it is past: in `x := x + 1` the second `x`
    /// is the outer one.
    fn leave(&mut self, node: Node<'t>) {
        match node.kind() {
            "const_spec"
            | "var_spec"
            | "parameter_declaration"
            | "variadic_parameter_declaration"
            | "type_parameter_declaration" => self.declare_in(Some(node)),
            "short_var_declaration" => self.declare_in(node.child_by_field_name("left")),
            "range_clause" | "receive_statement" if has_token(node, ":=") => {
                self.declare_in(node.child_by_field_name("left"));
            }
            "literal_value" => {
                self.literals.pop();
            }
            _ => {}
        }
        if is_scope(node) {
            for name in self.scopes.pop().unwrap_or_default() {
                if let Some(n) = self.declared.get_mut(name) {
                    *n -= 1;
                }
            }
        }
    }

    /// The node `up` levels above the parent of the one at hand.
    fn around(&self, up: usize) -> Option<Node<'t>> {
        self.above.iter().rev().nth(up).copied()
    }

    fn declare(&mut self, name: Node<'t>) {
        if let Some(scope) = self.scopes.last_mut() {
            let name = text(name, self.source);
            scope.push(name);
            *self.declared.entry(name).or_default() += 1;
        }
    }

    /// Declares the names written right under `list`.
    fn declare_in(&mut self, list: Option<Node<'t>>) {
        let Some(list) = list.filter(|_| !self.scopes.is_empty()) else {
            return;
        };
        let mut cursor = list.walk();
        for name in list.named_children(&mut cursor) {
            if name.kind() == "identifier" {
                self.declare(name);
            }
        }
    }

    /// Adds the read of `name`, of the package `owner` if given, unless a
    /// scope around it declares the name it starts with.
    fn read(&mut self, node: Node<'t>, owner: Option<Node<'t>>, name: Node<'t>) {
        let first = text(owner.unwrap_or(name), self.source);
        if first == "_" || self.declared.get(first).is_some_and(|&n| n > 0) {
            return;
        }
        let owner = owner.map(|o| text(o, self.source));
        self.hits
            .push(Hit::read(node, owner, text(name, self.source)));
    }

    /// Whether the identifier `node` names something where it stands rather
    /// than reads it: a declaration, what `=` writes to, a struct's field.
    fn names(&self, node: Node<'t>) -> bool {
        let (Some(parent), Some(outer)) = (self.around(0), self.around(1)) else {
            return false;
        };
        let is = |field: &str| outer.child_by_field_name(field) == Some(parent);
        match parent.kind() {
            "const_spec"
            | "var_spec"
            | "parameter_declaration"
            | "variadic_parameter_declaration"
            | "type_parameter_declaration" => true,
            "function_declaration" => parent.child_by_field_name("name") == Some(node),
            "expression_list" => match outer.kind() {
                "short_var_declaration" | "range_clause" | "receive_statement" => is("left"),
                "assignment_statement" => {
                    is("left")
                        && outer
                            .child_by_field_name("operator")
                            .is_some_and(|o| o.kind() == "=")
                }
                "type_switch_statement" => is("alias"),
                _ => false,
            },
            // `Foo{limit: 1}` names a field, `map[int]bool{limit: true}`
            // reads a constant. A type with a name is taken for a struct.
            "literal_element" => {
                outer.kind() == "keyed_element"
                    && is("key")
                    && !self.literals.last().copied().flatten().is_some_and(|t| {
                        matches!(
                            t.kind(),
                            "map_type" | "slice_type" | "array_type" | "implicit_length_array_type"
                        )
                    })
            }
            _ => false,
        }
    }

    /// The type of the literal whose `{…}` is at hand: the one written
    /// before it, or what the literal around it holds.
    fn literal_type(&self) -> Option<Node<'t>> {
        let parent = self.around(0)?;
        if parent.kind() == "composite_literal" {
            return parent.child_by_field_name("type");
        }
        let holder = self.literals.last().copied().flatten()?;
        let key = self
            .around(1)
            .is_some_and(|k| k.child_by_field_name("key") == Some(parent));
        let held = match holder.kind() {
            "map_type" => holder.child_by_field_name(if key { "key" } else { "value" }),
            _ => holder.child_by_field_name("element"),
        }?;
        // `[]*Foo{{…}}`
        if held.kind() == "pointer_type" {
            held.named_child(0)
        } else {
            Some(held)
        }
    }
}

/// Whether the names declared right inside `node` end with it. A function's
/// type is one too: `func(limit int)` names nothing outside itself.
fn is_scope(node: Node) -> bool {
    matches!(
        node.kind(),
        "function_declaration"
            | "method_declaration"
            | "func_literal"
            | "function_type"
            | "method_elem"
            | "block"
            | "if_statement"
            | "for_statement"
            | "expression_switch_statement"
            | "type_switch_statement"
            | "expression_case"
            | "type_case"
            | "default_case"
            | "communication_case"
    )
}

fn has_token(node: Node, token: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|c| c.kind() == token)
}
