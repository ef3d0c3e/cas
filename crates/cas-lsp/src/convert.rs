//! Byte ranges to and from LSP positions through [`LineIndex`], in the
//! negotiated encoding. A position inside a character means its start, one
//! past a line's content the content's end (CAS-DOC-60 §2).

use std::ops::Range;

use cas_lang::analysis::lines::{Encoding, LineIndex, Position};

/// The LSP range of the bytes `range`.
pub(crate) fn range(
    index: &LineIndex,
    range: &Range<usize>,
    encoding: Encoding,
) -> lsp_types::Range {
    lsp_types::Range {
        start: position(index, range.start, encoding),
        end: position(index, range.end, encoding),
    }
}

/// The LSP position of the byte `offset`.
pub(crate) fn position(
    index: &LineIndex,
    offset: usize,
    encoding: Encoding,
) -> lsp_types::Position {
    let p = index.position(offset, encoding);
    lsp_types::Position {
        line: p.line,
        character: p.character,
    }
}

/// The byte offset of an LSP position.
pub(crate) fn offset(
    index: &LineIndex,
    position: lsp_types::Position,
    encoding: Encoding,
) -> usize {
    index.offset(
        Position {
            line: position.line,
            character: position.character,
        },
        encoding,
    )
}
