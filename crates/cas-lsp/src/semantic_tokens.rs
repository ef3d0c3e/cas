//! Semantic tokens (CAS-DOC-61 §5): the parse's tokens in text order, a name
//! classed by its symbol's kind and any other token by its syntax kind,
//! multi-line tokens split per line, in the protocol's relative encoding.
//! A range answer is the full answer's tokens that overlap the range.

use std::ops::Range;

use cas_lang::analysis::lines::{Encoding, LineIndex, Position};
use cas_lang::analysis::symbols::{SymbolKind, symbols};
use cas_lang::{Names, SyntaxElement, SyntaxKind as K};
use lsp_types::{
    SemanticToken, SemanticTokenModifier, SemanticTokenType, SemanticTokens, SemanticTokensLegend,
};

use crate::documents::Document;

// Token types: indices into the legend's `tokenTypes`.
const KEYWORD: u32 = 0;
const NUMBER: u32 = 1;
const STRING: u32 = 2;
const COMMENT: u32 = 3;
const OPERATOR: u32 = 4;
const FUNCTION: u32 = 5;
const VARIABLE: u32 = 6;
const PARAMETER: u32 = 7;
const TYPE: u32 = 8;

// Token modifiers: bits of the legend's `tokenModifiers`.
const DECLARATION: u32 = 1;
const READONLY: u32 = 2;
const DEFAULT_LIBRARY: u32 = 4;

/// The legend the server advertises; the constants above index it.
pub(crate) fn legend() -> SemanticTokensLegend {
    SemanticTokensLegend {
        token_types: vec![
            SemanticTokenType::KEYWORD,
            SemanticTokenType::NUMBER,
            SemanticTokenType::STRING,
            SemanticTokenType::COMMENT,
            SemanticTokenType::OPERATOR,
            SemanticTokenType::FUNCTION,
            SemanticTokenType::VARIABLE,
            SemanticTokenType::PARAMETER,
            SemanticTokenType::TYPE,
        ],
        token_modifiers: vec![
            SemanticTokenModifier::DECLARATION,
            SemanticTokenModifier::READONLY,
            SemanticTokenModifier::DEFAULT_LIBRARY,
        ],
    }
}

/// One token on one line, in absolute terms: columns and length in the
/// negotiated encoding.
#[derive(Clone, Copy, Debug)]
struct Token {
    line: u32,
    start: u32,
    length: u32,
    kind: u32,
    modifiers: u32,
}

/// The tokens of the whole document.
pub(crate) fn full(document: &Document, encoding: Encoding) -> SemanticTokens {
    encode(&tokens(document, encoding))
}

/// The tokens of the full answer that overlap `range`. An empty range at a
/// position takes the tokens it lies in; an inverted one is empty at its
/// start.
pub(crate) fn range(
    document: &Document,
    range: lsp_types::Range,
    encoding: Encoding,
) -> SemanticTokens {
    let from = (range.start.line, range.start.character);
    let to = (range.end.line, range.end.character).max(from);
    let tokens: Vec<Token> = tokens(document, encoding)
        .into_iter()
        .filter(|t| {
            let start = (t.line, t.start);
            let end = (t.line, t.start.saturating_add(t.length));
            if from == to {
                start <= from && from < end
            } else {
                start < to && end > from
            }
        })
        .collect();
    encode(&tokens)
}

/// The document's tokens in text order, split per line.
fn tokens(document: &Document, encoding: Encoding) -> Vec<Token> {
    let symbols = symbols(&document.parse, Names::english());
    // The names by start, walked alongside the tokens.
    let mut names: Vec<(Range<usize>, SymbolKind, bool)> = symbols
        .occurrences()
        .iter()
        .map(|o| {
            let kind = symbols.symbols()[o.symbol.0].kind;
            (o.range.clone(), kind, o.definition)
        })
        .collect();
    names.sort_by_key(|(range, _, _)| range.start);
    let mut next = 0;
    let mut out = Vec::new();
    for token in document
        .parse
        .syntax()
        .descendants_with_tokens()
        .filter_map(SyntaxElement::into_token)
    {
        let r = token.text_range();
        let r = usize::from(r.start())..usize::from(r.end());
        let class = if token.kind() == K::Ident {
            while names.get(next).is_some_and(|(n, _, _)| n.end <= r.start) {
                next += 1;
            }
            match names.get(next) {
                Some((n, kind, definition)) if n.start <= r.start && r.end <= n.end => {
                    let (kind, modifiers) = of_symbol(*kind);
                    Some((kind, modifiers | if *definition { DECLARATION } else { 0 }))
                }
                // A name in an error node: no token, the TextMate colour shows.
                _ => None,
            }
        } else {
            of_syntax(token.kind()).map(|kind| (kind, 0))
        };
        if let Some((kind, modifiers)) = class {
            split(&mut out, &document.index, &r, encoding, kind, modifiers);
        }
    }
    out
}

/// The type and modifiers of a name of `kind`.
fn of_symbol(kind: SymbolKind) -> (u32, u32) {
    match kind {
        SymbolKind::Builtin(_) if kind.is_value() => (VARIABLE, READONLY | DEFAULT_LIBRARY),
        SymbolKind::Imaginary => (VARIABLE, READONLY | DEFAULT_LIBRARY),
        // Settings such as `Digits` fall here: nothing tells them from
        // commands (a known limitation).
        SymbolKind::Builtin(_) | SymbolKind::Planned => (FUNCTION, DEFAULT_LIBRARY),
        SymbolKind::Syntax(_) => (KEYWORD, DEFAULT_LIBRARY),
        SymbolKind::Type(_) => (TYPE, DEFAULT_LIBRARY),
        SymbolKind::Function => (FUNCTION, 0),
        SymbolKind::Variable | SymbolKind::Local => (VARIABLE, 0),
        SymbolKind::Parameter => (PARAMETER, 0),
    }
}

/// The type of any other token, or none for punctuation, whitespace, line
/// breaks, `Error` and stray names.
fn of_syntax(kind: K) -> Option<u32> {
    match kind {
        k if k.is_keyword() => Some(KEYWORD),
        K::Number | K::Superscript => Some(NUMBER),
        K::String => Some(STRING),
        K::LineComment | K::BlockComment => Some(COMMENT),
        K::LParen
        | K::RParen
        | K::LBracket
        | K::RBracket
        | K::LBrace
        | K::RBrace
        | K::Comma
        | K::Semicolon => None,
        k if (K::Plus..=K::FourthRoot).contains(&k) => Some(OPERATOR),
        _ => None,
    }
}

/// Pushes the bytes `range` as one token per line segment, each from the
/// token's start (or the line's) to the line's content end (or the token's),
/// breaks excluded; empty segments are dropped.
fn split(
    out: &mut Vec<Token>,
    index: &LineIndex,
    range: &Range<usize>,
    encoding: Encoding,
    kind: u32,
    modifiers: u32,
) {
    let start = index.position(range.start, encoding);
    let end = index.position(range.end, encoding);
    for line in start.line..=end.line {
        let from = if line == start.line {
            start.character
        } else {
            0
        };
        let to = if line == end.line {
            end.character
        } else {
            // A column past the content is the content's end.
            let content_end = index.offset(
                Position {
                    line,
                    character: u32::MAX,
                },
                encoding,
            );
            index.position(content_end, encoding).character
        };
        if to > from {
            out.push(Token {
                line,
                start: from,
                length: to - from,
                kind,
                modifiers,
            });
        }
    }
}

/// `tokens`, in text order, in the protocol's relative encoding.
fn encode(tokens: &[Token]) -> SemanticTokens {
    let mut previous = (0, 0);
    let data = tokens
        .iter()
        .map(|t| {
            let delta_line = t.line - previous.0;
            let delta_start = if delta_line == 0 {
                t.start - previous.1
            } else {
                t.start
            };
            previous = (t.line, t.start);
            SemanticToken {
                delta_line,
                delta_start,
                length: t.length,
                token_type: t.kind,
                token_modifiers_bitset: t.modifiers,
            }
        })
        .collect();
    SemanticTokens {
        result_id: None,
        data,
    }
}
