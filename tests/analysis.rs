use abl_lsp::analysis::{definition, diagnostics, symbols};
use abl_lsp::document::Document;
use abl_lsp::line_index::Encoding;
use tower_lsp_server::ls_types::{
    DocumentSymbol, Position, Range, SymbolKind, TextDocumentContentChangeEvent,
};

fn load(name: &str) -> Document {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    Document::new(std::fs::read_to_string(path).unwrap(), Encoding::Utf16)
}

/// Offset de la `n`-ième occurrence (0 = première) de `needle`, + `shift`.
fn at(doc: &Document, needle: &str, n: usize, shift: usize) -> usize {
    doc.text.match_indices(needle).nth(n).unwrap().0 + shift
}

/// Ligne (0-based) du nom de la définition trouvée.
fn goto(doc: &Document, needle: &str, n: usize) -> Option<(u32, String)> {
    let def = definition::find_definition(doc, at(doc, needle, n, 1))?;
    let name = definition::name_node(def);
    Some((doc.position(name.start_byte()).line, def.kind().to_string()))
}

fn flatten(syms: &[DocumentSymbol], depth: usize, out: &mut Vec<String>) {
    for s in syms {
        out.push(format!("{}{} {:?}", "  ".repeat(depth), s.name, s.kind));
        if let Some(c) = &s.children {
            flatten(c, depth + 1, out);
        }
    }
}

#[test]
fn valid_files_have_no_diagnostics() {
    for f in ["sample.p", "Client.cls"] {
        let doc = load(f);
        assert!(diagnostics::syntax_diagnostics(&doc).is_empty(), "{f}");
    }
}

#[test]
fn broken_file_reports_errors_on_one_line() {
    let doc = load("broken.p");
    let diags = diagnostics::syntax_diagnostics(&doc);
    assert!(!diags.is_empty());
    for d in &diags {
        assert_eq!(d.range.start.line, d.range.end.line, "{d:?}");
        assert!(
            d.message.starts_with("Erreur de syntaxe") || d.message.starts_with("Élément manquant")
        );
    }
    assert!(diags.iter().any(|d| d.range.start.line == 1), "{diags:#?}");
}

#[test]
fn procedure_outline() {
    let doc = load("sample.p");
    let mut lines = Vec::new();
    flatten(&symbols::document_symbols(&doc), 0, &mut lines);
    assert_eq!(
        lines,
        vec![
            "cNom Variable",
            "iTotal Variable",
            "ttClient Struct",
            "  CustNum Field",
            "  Name Field",
            "bClient Variable",
            "Double Function",
            "CalculerTotal Function",
            "  piBase Variable",
            "  piRes Variable",
            "  iLocal Variable",
        ]
    );
}

#[test]
fn class_outline() {
    let doc = load("Client.cls");
    let syms = symbols::document_symbols(&doc);
    assert_eq!(syms.len(), 1);
    assert_eq!(syms[0].name, "demo.Client");
    assert_eq!(syms[0].kind, SymbolKind::CLASS);
    let mut lines = Vec::new();
    flatten(&syms, 0, &mut lines);
    assert!(lines.contains(&"  Nom Property".to_string()), "{lines:#?}");
    assert!(lines.contains(&"  Modifie Event".to_string()));
    assert!(lines.contains(&"  Client Constructor".to_string()));
    assert!(lines.contains(&"  Incrementer Method".to_string()));
    assert!(lines.contains(&"    iPas Variable".to_string()));
}

#[test]
fn goto_definition_in_procedure_file() {
    let doc = load("sample.p");
    // Appel de fonction -> FUNCTION Double
    assert_eq!(
        goto(&doc, "Double(", 0),
        Some((11, "function_definition".into()))
    );
    // Paramètre de fonction
    assert_eq!(goto(&doc, "piVal *", 0), Some((11, "parameter".into())));
    // Variable locale à la procédure
    assert_eq!(
        goto(&doc, "iLocal +", 0),
        Some((18, "variable_definition".into()))
    );
    // Variable globale utilisée dans la procédure
    assert_eq!(
        goto(&doc, "iTotal.", 0),
        Some((2, "variable_definition".into()))
    );
    // RUN -> PROCEDURE
    assert_eq!(
        goto(&doc, "CalculerTotal (", 0),
        Some((15, "procedure_definition".into()))
    );
    // Insensible à la casse
    assert_eq!(
        goto(&doc, "cNom.", 0),
        Some((1, "variable_definition".into()))
    );
    // table.champ -> champ de la temp-table
    assert_eq!(
        goto(&doc, "Name cNom", 0),
        Some((6, "temp_table_field".into()))
    );
    // Mot-clé : pas de définition
    assert_eq!(
        definition::find_definition(&doc, at(&doc, "MESSAGE", 0, 1)),
        None
    );
}

#[test]
fn local_shadows_global() {
    let text = "DEFINE VARIABLE x AS INTEGER NO-UNDO.\n\
                PROCEDURE p:\n    DEFINE VARIABLE X AS CHARACTER NO-UNDO.\n    x = \"a\".\nEND PROCEDURE.\n\
                x = 1.\n";
    let doc = Document::new(text.into(), Encoding::Utf16);
    assert_eq!(goto(&doc, "x = \"a\"", 0).unwrap().0, 2);
    assert_eq!(goto(&doc, "x = 1", 0).unwrap().0, 0);
}

#[test]
fn goto_definition_in_class() {
    let doc = load("Client.cls");
    assert_eq!(
        goto(&doc, "Afficher()", 0),
        Some((17, "method_definition".into()))
    );
    assert_eq!(
        goto(&doc, "iCompteur =", 0),
        Some((4, "variable_definition".into()))
    );
    assert_eq!(
        goto(&doc, "iPas.", 0),
        Some((12, "variable_definition".into()))
    );
    assert_eq!(goto(&doc, "pcNom.", 0), Some((7, "parameter".into())));
    assert_eq!(
        goto(&doc, "Nom iCompteur", 0),
        Some((3, "property_definition".into()))
    );
}

#[test]
fn incremental_edit_matches_full_parse() {
    let mut doc = load("sample.p");
    // Remplace "cNom = \"Bonjour\"." (ligne 23) par une ligne cassée, puis la rétablit.
    let line = 23;
    let change = |text: &str, end_char: u32| TextDocumentContentChangeEvent {
        range: Some(Range::new(
            Position::new(line, 0),
            Position::new(line, end_char),
        )),
        range_length: None,
        text: text.into(),
    };
    doc.apply_changes(vec![change("cNom = (\"é\" + .", 17)]);
    assert!(doc.text.contains("cNom = (\"é\" + .\nRUN"), "{}", doc.text);
    assert!(!diagnostics::syntax_diagnostics(&doc).is_empty());
    let fresh = Document::new(doc.text.clone(), Encoding::Utf16);
    assert_eq!(
        doc.tree.root_node().to_sexp(),
        fresh.tree.root_node().to_sexp()
    );

    doc.apply_changes(vec![change("cNom = \"Bonjour\".", 15)]);
    assert!(
        diagnostics::syntax_diagnostics(&doc).is_empty(),
        "{}",
        doc.text
    );
    assert_eq!(
        goto(&doc, "Double(", 0),
        Some((11, "function_definition".into()))
    );
}

#[test]
fn unexpanded_include_is_a_warning() {
    use tower_lsp_server::ls_types::DiagnosticSeverity;
    let doc = Document::new(
        "DEFINE VARIABLE x AS CHARACTER NO-UNDO.\nx = {fn getValue}.\n".into(),
        Encoding::Utf16,
    );
    let diags = diagnostics::syntax_diagnostics(&doc);
    assert!(!diags.is_empty());
    assert!(
        diags
            .iter()
            .all(|d| d.severity == Some(DiagnosticSeverity::WARNING)),
        "{diags:#?}"
    );
}
