//! Symboles du document (plan / outline) à partir des définitions ABL.

use tower_lsp_server::ls_types::{DocumentSymbol, SymbolKind};
use tree_sitter::Node;

use super::named_children;
use crate::document::Document;

/// Correspondance type de nœud -> genre de symbole LSP.
/// `None` : le nœud est une définition reconnue pour go-to-definition mais
/// n'apparaît pas dans le plan.
pub(crate) fn symbol_kind(kind: &str) -> Option<SymbolKind> {
    Some(match kind {
        "class_definition" => SymbolKind::CLASS,
        "interface_definition" => SymbolKind::INTERFACE,
        "enum_statement" => SymbolKind::ENUM,
        "method_definition" => SymbolKind::METHOD,
        "constructor_definition" => SymbolKind::CONSTRUCTOR,
        "destructor_definition" => SymbolKind::METHOD,
        "property_definition" => SymbolKind::PROPERTY,
        "event_definition" => SymbolKind::EVENT,
        "procedure_definition" | "function_definition" => SymbolKind::FUNCTION,
        "variable_definition" | "parameter_definition" => SymbolKind::VARIABLE,
        "buffer_definition" => SymbolKind::VARIABLE,
        "temp_table_definition" | "work_table_definition" | "workfile_definition" => {
            SymbolKind::STRUCT
        }
        "temp_table_field" => SymbolKind::FIELD,
        "dataset_definition"
        | "data_source_definition"
        | "query_definition"
        | "stream_definition"
        | "frame_definition"
        | "browse_definition"
        | "button_definition"
        | "menu_definition"
        | "submenu_definition"
        | "image_definition"
        | "rectangle_definition" => SymbolKind::OBJECT,
        _ => return None,
    })
}

/// Libellé court affiché à côté du nom.
fn detail(doc: &Document, node: Node) -> Option<String> {
    let field = |f: &str| {
        node.child_by_field_name(f)
            .map(|n| doc.node_text(n).to_string())
    };
    match node.kind() {
        "procedure_definition" => Some("PROCEDURE".into()),
        "function_definition" => field("type").map(|t| format!("FUNCTION RETURNS {t}")),
        "destructor_definition" => Some("DESTRUCTOR".into()),
        "buffer_definition" => field("table").map(|t| format!("BUFFER FOR {t}")),
        "temp_table_definition" => Some("TEMP-TABLE".into()),
        "dataset_definition" => Some("DATASET".into()),
        "query_definition" => Some("QUERY".into()),
        "stream_definition" => Some("STREAM".into()),
        "frame_definition" => Some("FRAME".into()),
        "class_definition" => field("super").map(|s| format!("INHERITS {s}")),
        "parameter_definition" => {
            let dir = field("direction").unwrap_or_else(|| "INPUT".into());
            Some(match field("type") {
                Some(t) => format!("{} PARAMETER AS {t}", dir.to_uppercase()),
                None => format!("{} PARAMETER", dir.to_uppercase()),
            })
        }
        _ => field("type"),
    }
}

pub fn document_symbols(doc: &Document) -> Vec<DocumentSymbol> {
    let mut out = Vec::new();
    collect(doc, doc.tree.root_node(), &mut out);
    out
}

fn collect(doc: &Document, node: Node, out: &mut Vec<DocumentSymbol>) {
    for child in named_children(node) {
        if let (Some(kind), Some(name)) =
            (symbol_kind(child.kind()), child.child_by_field_name("name"))
        {
            let mut children = Vec::new();
            collect(doc, child, &mut children);
            #[allow(deprecated)]
            out.push(DocumentSymbol {
                name: doc.node_text(name).to_string(),
                detail: detail(doc, child),
                kind,
                tags: None,
                deprecated: None,
                range: doc.range_of(child),
                selection_range: doc.range_of(name),
                children: (!children.is_empty()).then_some(children),
            });
        } else {
            collect(doc, child, out);
        }
    }
}
