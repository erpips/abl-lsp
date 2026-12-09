//! Go-to-definition à l'intérieur d'un seul fichier.
//!
//! Résolution par portées : on remonte depuis l'identifiant sous le curseur
//! et, pour chaque portée englobante (méthode, procédure, fonction, classe,
//! fichier), on cherche une définition portant ce nom. L'ABL étant insensible
//! à la casse, la comparaison l'est aussi.

use tree_sitter::Node;

use super::{is_scope, named_children, same_name};
use crate::document::Document;

/// Ce que l'on cherche, selon le contexte syntaxique de l'identifiant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Want {
    Any,
    /// Cible d'un RUN : procédure interne.
    Procedure,
    /// Appel `nom(...)` : fonction, méthode.
    Callable,
}

/// Renvoie le nœud de définition (le nœud complet, pas seulement son nom).
pub fn find_definition<'t>(doc: &'t Document, offset: usize) -> Option<Node<'t>> {
    let ident = identifier_at(doc, offset)?;
    let name = doc.node_text(ident);

    // `table.champ` : si le curseur est sur le champ, on cherche le champ de
    // la temp-table (ou de la table d'un buffer).
    if let Some(parent) = ident.parent()
        && parent.kind() == "qualified_name"
        && parent.child_by_field_name("right") == Some(ident)
        && let Some(left) = parent.child_by_field_name("left")
        && let Some(field) = find_field(doc, ident, doc.node_text(left), name)
    {
        return Some(field);
    }

    let is_field = |p: Node, f: &str| p.child_by_field_name(f) == Some(ident);
    let want = match ident.parent() {
        Some(p) if p.kind() == "run_statement" && is_field(p, "procedure") => Want::Procedure,
        Some(p) if p.kind() == "function_call" && is_field(p, "function") => Want::Callable,
        _ => Want::Any,
    };

    // Portées englobantes, de la plus proche à la plus large.
    let mut scope = Some(ident);
    while let Some(s) = scope {
        if is_scope(s.kind()) {
            let mut found = Vec::new();
            defs_in_scope(doc, s, name, want, &mut found);
            if let Some(best) = pick(found) {
                return Some(best);
            }
        }
        scope = s.parent();
    }

    // Repli : n'importe quelle définition du fichier (champs de temp-table
    // référencés sans préfixe dans un FOR EACH, par exemple).
    let mut found = Vec::new();
    all_defs(doc, doc.tree.root_node(), name, &mut found);
    pick(found)
}

/// Renvoie le nœud du nom d'une définition (pour la sélection).
pub fn name_node(def: Node) -> Node {
    def.child_by_field_name("name").unwrap_or(def)
}

fn identifier_at(doc: &Document, offset: usize) -> Option<Node<'_>> {
    let root = doc.tree.root_node();
    let try_at = |o: usize| {
        let n = root.named_descendant_for_byte_range(o, o)?;
        (n.kind() == "identifier").then_some(n)
    };
    try_at(offset).or_else(|| offset.checked_sub(1).and_then(try_at))
}

/// Préfère une vraie définition à une déclaration FORWARD.
fn pick(found: Vec<Node>) -> Option<Node> {
    found
        .iter()
        .find(|n| n.kind() != "function_forward_definition")
        .or(found.first())
        .copied()
}

fn is_definition(kind: &str) -> bool {
    super::symbols::symbol_kind(kind).is_some()
        || matches!(kind, "parameter" | "function_forward_definition")
}

fn matches_want(kind: &str, want: Want) -> bool {
    match want {
        Want::Any => true,
        Want::Procedure => kind == "procedure_definition",
        Want::Callable => matches!(
            kind,
            "function_definition" | "function_forward_definition" | "method_definition"
        ),
    }
}

/// Définitions déclarées directement dans `scope` (sans descendre dans les
/// portées imbriquées, dont seul le nom appartient à la portée courante).
fn defs_in_scope<'t>(
    doc: &'t Document,
    scope: Node<'t>,
    name: &str,
    want: Want,
    out: &mut Vec<Node<'t>>,
) {
    for child in named_children(scope) {
        check(doc, child, name, want, out);
        // Les champs d'une temp-table ne sont pas des noms de la portée.
        if !is_scope(child.kind()) && child.kind() != "temp_table_definition" {
            defs_in_scope(doc, child, name, want, out);
        }
    }
}

fn all_defs<'t>(doc: &'t Document, node: Node<'t>, name: &str, out: &mut Vec<Node<'t>>) {
    for child in named_children(node) {
        check(doc, child, name, Want::Any, out);
        all_defs(doc, child, name, out);
    }
}

fn check<'t>(doc: &Document, node: Node<'t>, name: &str, want: Want, out: &mut Vec<Node<'t>>) {
    if is_definition(node.kind())
        && node.kind() != "temp_table_field"
        && matches_want(node.kind(), want)
        && let Some(n) = node.child_by_field_name("name")
        && same_name(doc.node_text(n), name)
    {
        out.push(node);
    }
}

/// `left.right` : résout `left` en temp-table (directement ou via un buffer)
/// puis cherche le champ `right`.
fn find_field<'t>(doc: &'t Document, at: Node<'t>, table: &str, field: &str) -> Option<Node<'t>> {
    let mut found = Vec::new();
    let mut scope = Some(at);
    while let Some(s) = scope {
        if is_scope(s.kind()) {
            defs_in_scope(doc, s, table, Want::Any, &mut found);
            if !found.is_empty() {
                break;
            }
        }
        scope = s.parent();
    }
    let mut def = *found.first()?;
    if def.kind() == "buffer_definition" {
        let target = doc.node_text(def.child_by_field_name("table")?);
        let mut tables = Vec::new();
        all_defs(doc, doc.tree.root_node(), target, &mut tables);
        def = *tables
            .iter()
            .find(|n| n.kind() == "temp_table_definition")?;
    }
    if def.kind() != "temp_table_definition" {
        return None;
    }
    named_children(def).find(|c| {
        c.kind() == "temp_table_field"
            && c.child_by_field_name("name")
                .is_some_and(|n| same_name(doc.node_text(n), field))
    })
}
