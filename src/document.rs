//! Un document ouvert : son texte, son arbre syntaxique et son index de lignes.

use tower_lsp_server::ls_types::{Position, Range, TextDocumentContentChangeEvent};
use tree_sitter::{InputEdit, Node, Parser, Point, Tree};

use crate::line_index::{Encoding, LineIndex};

pub fn language() -> tree_sitter::Language {
    tree_sitter_abl::LANGUAGE.into()
}

fn new_parser() -> Parser {
    let mut parser = Parser::new();
    parser
        .set_language(&language())
        .expect("version de grammaire tree-sitter-abl incompatible");
    parser
}

pub struct Document {
    pub text: String,
    pub tree: Tree,
    pub index: LineIndex,
    pub encoding: Encoding,
}

impl Document {
    pub fn new(text: String, encoding: Encoding) -> Self {
        let tree = new_parser()
            .parse(&text, None)
            .expect("le parser n'a pas de langage");
        let index = LineIndex::new(&text);
        Self {
            text,
            tree,
            index,
            encoding,
        }
    }

    /// Applique des modifications (synchronisation incrémentale ou complète)
    /// puis reparse en réutilisant l'ancien arbre.
    pub fn apply_changes(&mut self, changes: Vec<TextDocumentContentChangeEvent>) {
        for change in changes {
            match change.range {
                None => {
                    self.text = change.text;
                    self.index = LineIndex::new(&self.text);
                    self.tree = new_parser().parse(&self.text, None).expect("parse");
                    continue;
                }
                Some(range) => {
                    let start = self.index.offset(&self.text, range.start, self.encoding);
                    let old_end = self
                        .index
                        .offset(&self.text, range.end, self.encoding)
                        .max(start);
                    let start_position = self.point(start);
                    let old_end_position = self.point(old_end);
                    self.text.replace_range(start..old_end, &change.text);
                    self.index = LineIndex::new(&self.text);
                    let new_end = start + change.text.len();
                    let new_end_position = self.point(new_end);
                    self.tree.edit(&InputEdit {
                        start_byte: start,
                        old_end_byte: old_end,
                        new_end_byte: new_end,
                        start_position,
                        old_end_position,
                        new_end_position,
                    });
                }
            }
        }
        self.tree = new_parser()
            .parse(&self.text, Some(&self.tree))
            .expect("parse");
    }

    fn point(&self, offset: usize) -> Point {
        let (row, column) = self.index.line_col(offset);
        Point { row, column }
    }

    pub fn offset(&self, pos: Position) -> usize {
        self.index.offset(&self.text, pos, self.encoding)
    }

    pub fn position(&self, offset: usize) -> Position {
        self.index.position(&self.text, offset, self.encoding)
    }

    pub fn range_of(&self, node: Node) -> Range {
        Range::new(
            self.position(node.start_byte()),
            self.position(node.end_byte()),
        )
    }

    pub fn node_text(&self, node: Node) -> &str {
        &self.text[node.byte_range()]
    }
}
