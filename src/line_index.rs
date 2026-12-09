//! Conversion entre offsets en octets (tree-sitter) et positions LSP.
//!
//! LSP compte par défaut les colonnes en unités UTF-16 ; les clients qui le
//! proposent (Neovim par exemple) peuvent négocier UTF-8, ce qui évite toute
//! conversion.

use tower_lsp_server::ls_types::Position;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encoding {
    Utf8,
    #[default]
    Utf16,
}

#[derive(Debug, Clone)]
pub struct LineIndex {
    /// Offset en octets du début de chaque ligne.
    line_starts: Vec<usize>,
}

impl LineIndex {
    pub fn new(text: &str) -> Self {
        let mut line_starts = vec![0];
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(i + 1);
            }
        }
        Self { line_starts }
    }

    pub fn line_start(&self, line: usize) -> Option<usize> {
        self.line_starts.get(line).copied()
    }

    /// Offset en octets -> (ligne, colonne en octets).
    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        let line = match self.line_starts.binary_search(&offset) {
            Ok(l) => l,
            Err(l) => l - 1,
        };
        (line, offset - self.line_starts[line])
    }

    /// Offset en octets -> position LSP.
    pub fn position(&self, text: &str, offset: usize, enc: Encoding) -> Position {
        let offset = offset.min(text.len());
        let (line, col) = self.line_col(offset);
        let character = match enc {
            Encoding::Utf8 => col,
            Encoding::Utf16 => {
                let start = self.line_starts[line];
                text.get(start..offset)
                    .map(|s| s.encode_utf16().count())
                    .unwrap_or(col)
            }
        };
        Position::new(line as u32, character as u32)
    }

    /// Position LSP -> offset en octets (borné à la fin de la ligne).
    pub fn offset(&self, text: &str, pos: Position, enc: Encoding) -> usize {
        let Some(start) = self.line_start(pos.line as usize) else {
            return text.len();
        };
        let end = self.line_start(pos.line as usize + 1).unwrap_or(text.len());
        // La fin de ligne ne fait pas partie de la ligne (spécification LSP).
        let line = text[start..end].trim_end_matches(['\n', '\r']);
        let col = pos.character as usize;
        let rel = match enc {
            Encoding::Utf8 => {
                let mut c = col.min(line.len());
                while !line.is_char_boundary(c) {
                    c -= 1;
                }
                c
            }
            Encoding::Utf16 => {
                let mut units = 0;
                let mut rel = line.len();
                for (i, ch) in line.char_indices() {
                    if units >= col {
                        rel = i;
                        break;
                    }
                    units += ch.len_utf16();
                }
                rel
            }
        };
        start + rel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_roundtrip() {
        let text = "a = \"é😀\".\nb = 1.\n";
        let idx = LineIndex::new(text);
        let off = text.find("\".").unwrap();
        let pos = idx.position(text, off, Encoding::Utf16);
        assert_eq!(pos, Position::new(0, 8));
        assert_eq!(idx.offset(text, pos, Encoding::Utf16), off);
        let pos8 = idx.position(text, off, Encoding::Utf8);
        assert_eq!(pos8, Position::new(0, off as u32));
        let b = text.find('b').unwrap();
        assert_eq!(idx.position(text, b, Encoding::Utf16), Position::new(1, 0));
    }
}
