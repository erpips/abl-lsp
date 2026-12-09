pub mod definition;
pub mod diagnostics;
pub mod symbols;

use tree_sitter::Node;

/// Nœuds qui ouvrent une portée pour les définitions locales.
pub(crate) fn is_scope(kind: &str) -> bool {
    matches!(
        kind,
        "source_code"
            | "class_definition"
            | "interface_definition"
            | "procedure_definition"
            | "function_definition"
            | "method_definition"
            | "constructor_definition"
            | "destructor_definition"
    )
}

/// Comparaison de noms : l'ABL est insensible à la casse.
pub(crate) fn same_name(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.to_lowercase() == b.to_lowercase()
}

pub(crate) fn named_children<'t>(node: Node<'t>) -> impl Iterator<Item = Node<'t>> {
    let mut cursor = node.walk();
    let children: Vec<_> = node.named_children(&mut cursor).collect();
    children.into_iter()
}
