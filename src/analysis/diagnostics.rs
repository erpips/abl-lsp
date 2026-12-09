//! Diagnostics de syntaxe à partir des nœuds ERROR et MISSING de tree-sitter.

use tower_lsp_server::ls_types::{Diagnostic, DiagnosticSeverity, Position, Range};
use tree_sitter::Node;

use crate::document::Document;

const SOURCE: &str = "abl";
const MAX_DIAGNOSTICS: usize = 200;

pub fn syntax_diagnostics(doc: &Document) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let root = doc.tree.root_node();
    if root.has_error() {
        visit(doc, root, &mut out);
    }
    out
}

fn visit(doc: &Document, node: Node, out: &mut Vec<Diagnostic>) {
    if out.len() >= MAX_DIAGNOSTICS {
        return;
    }
    if node.is_missing() {
        let kind = node.grammar_name();
        let message = match kind {
            "." | ";" => "Point manquant en fin d'instruction".to_string(),
            _ if node.is_named() => format!("Élément manquant : {}", kind.replace('_', " ")),
            _ => format!("Élément manquant : « {kind} »"),
        };
        let pos = doc.position(node.start_byte());
        out.push(diag(Range::new(pos, pos), message));
        return;
    }

    let mut cursor = node.walk();
    let children: Vec<Node> = node.children(&mut cursor).collect();
    let child_has_error = children.iter().any(|c| c.has_error() || c.is_missing());

    if node.is_error() && !children.iter().any(|c| c.is_error()) {
        // ERROR « feuille » : on la signale, restreinte à sa première ligne
        // pour ne pas souligner tout un bloc.
        let range = first_line_range(doc, node);
        let mut d = diag(range, unexpected_message(doc, node));
        if line_has_unexpanded_include(doc, range.start.line) {
            // Le préprocesseur n'est pas encore implémenté : une référence
            // {include.i arg} au milieu d'une expression ou d'une instruction
            // n'est pas analysable telle quelle. On l'indique sans bloquer.
            d.severity = Some(DiagnosticSeverity::WARNING);
            d.message
                .push_str(" (probablement un include {…} non développé)");
        }
        out.push(d);
        // Ses enfants peuvent encore contenir des MISSING.
    }
    if child_has_error {
        for child in children {
            if child.has_error() || child.is_missing() {
                visit(doc, child, out);
            }
        }
    }
}

fn line_has_unexpanded_include(doc: &Document, line: u32) -> bool {
    let Some(start) = doc.index.line_start(line as usize) else {
        return false;
    };
    let end = doc
        .index
        .line_start(line as usize + 1)
        .unwrap_or(doc.text.len());
    doc.text[start..end]
        .match_indices('{')
        .any(|(i, _)| !doc.text[start + i..].starts_with("{&"))
}

fn first_line_range(doc: &Document, node: Node) -> Range {
    let start = doc.position(node.start_byte());
    let mut end = doc.position(node.end_byte());
    if end.line != start.line {
        let line_end = doc
            .index
            .line_start(start.line as usize + 1)
            .map(|o| o.saturating_sub(1))
            .unwrap_or(doc.text.len());
        let line_end = trim_cr(&doc.text, node.start_byte(), line_end);
        end = doc.position(line_end);
        if end == start {
            end = Position::new(start.line, start.character + 1);
        }
    }
    Range::new(start, end)
}

fn trim_cr(text: &str, start: usize, mut end: usize) -> usize {
    while end > start && text.as_bytes()[end - 1] == b'\r' {
        end -= 1;
    }
    end
}

fn unexpected_message(doc: &Document, node: Node) -> String {
    let text = doc.node_text(node);
    let first = text.lines().next().unwrap_or("").trim();
    if first.is_empty() {
        return "Erreur de syntaxe".to_string();
    }
    let snippet: String = first.chars().take(40).collect();
    let ellipsis = if first.chars().count() > 40 {
        "…"
    } else {
        ""
    };
    format!("Erreur de syntaxe près de « {snippet}{ellipsis} »")
}

fn diag(range: Range, message: String) -> Diagnostic {
    Diagnostic {
        range,
        severity: Some(DiagnosticSeverity::ERROR),
        source: Some(SOURCE.to_string()),
        message,
        ..Default::default()
    }
}
