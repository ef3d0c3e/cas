//! Signature help (CAS-DOC-61 §7): the innermost unclosed call's callee, a
//! reserved name with a docs signature or a user function with its rules,
//! as labels whose parameters are UTF-16 offsets into the label, with the
//! active parameter of each.

use cas_lang::Names;
use cas_lang::analysis::cursor::cursor;
use cas_lang::analysis::docs::docs;
use cas_lang::analysis::lines::Encoding;
use cas_lang::analysis::symbols::{Rule, SymbolKind, symbols};
use lsp_types::{
    Documentation, MarkupContent, MarkupKind, ParameterInformation, ParameterLabel, Position,
    SignatureHelp, SignatureInformation,
};

use crate::convert;
use crate::documents::Document;

/// One signature before the active parameter is set: its label, each
/// parameter's UTF-16 offsets into it, and whether the last is a spread.
struct Signature {
    label: String,
    parameters: Vec<[u32; 2]>,
    spread: bool,
    documentation: Option<String>,
}

/// The signatures of the call at `position`, or `None` when there is no
/// call or its callee has none.
pub(crate) fn signature_help(
    document: &Document,
    position: Position,
    encoding: Encoding,
) -> Option<SignatureHelp> {
    let offset = convert::offset(&document.index, position, encoding);
    let call = cursor(&document.parse, offset).call?;
    let names = Names::english();
    let symbols = symbols(&document.parse, names);
    let occurrence = symbols.at(call.callee.start)?;
    if occurrence.range != call.callee {
        return None;
    }
    let info = &symbols.symbols()[occurrence.symbol.0];
    let signatures: Vec<Signature> = match info.kind {
        SymbolKind::Builtin(_)
        | SymbolKind::Imaginary
        | SymbolKind::Syntax(_)
        | SymbolKind::Planned => {
            let doc = docs().get(names.target(&info.name)?)?;
            let sig = doc.signature.as_deref()?;
            let (label, parameters) = builtin(&document.text[call.callee.clone()], sig);
            let spread = parameters.last().is_some_and(|p| p.ends_with("..."));
            vec![Signature {
                label,
                parameters: parameters.iter().map(|p| p.offsets).collect(),
                spread,
                documentation: doc.summary.clone(),
            }]
        }
        SymbolKind::Function => symbols
            .rules(occurrence.symbol)
            .iter()
            .map(|r| rule(&document.text, r))
            .collect(),
        _ => return None,
    };
    if signatures.is_empty() {
        return None;
    }
    let n = call.argument;
    let first = signatures
        .iter()
        .position(|s| s.parameters.len() > n || s.spread)
        .unwrap_or(0);
    Some(SignatureHelp {
        signatures: signatures
            .into_iter()
            .map(|s| SignatureInformation {
                active_parameter: active(s.parameters.len(), n, s.spread),
                label: s.label,
                documentation: s.documentation.map(|value| {
                    Documentation::MarkupContent(MarkupContent {
                        kind: MarkupKind::Markdown,
                        value,
                    })
                }),
                parameters: Some(
                    s.parameters
                        .into_iter()
                        .map(|offsets| ParameterInformation {
                            label: ParameterLabel::LabelOffsets(offsets),
                            documentation: None,
                        })
                        .collect(),
                ),
            })
            .collect(),
        active_signature: Some(saturate(first)),
        active_parameter: None,
    })
}

/// The active parameter for argument `n` of `p` parameters: `n` inside, one
/// past the end (`p`) beyond it, the spread (`p - 1`) when the last is one,
/// none without parameters.
fn active(p: usize, n: usize, spread: bool) -> Option<u32> {
    if p == 0 {
        None
    } else if n < p {
        Some(saturate(n))
    } else if spread {
        Some(saturate(p - 1))
    } else {
        Some(saturate(p))
    }
}

/// One piece of a docs signature: its text and its offsets in the label.
struct Piece<'a> {
    text: &'a str,
    offsets: [u32; 2],
}

impl Piece<'_> {
    fn ends_with(&self, suffix: &str) -> bool {
        self.text.ends_with(suffix)
    }
}

/// The label `spelling(sig)` of a docs signature, and its parameters: the
/// pieces of `sig` between top-level commas (outside `()` and `[]`).
fn builtin<'a>(spelling: &str, sig: &'a str) -> (String, Vec<Piece<'a>>) {
    let label = label(spelling, sig);
    let base = units(spelling) + 1;
    let mut pieces = Vec::new();
    if !sig.trim().is_empty() {
        let (mut depth, mut start) = (0usize, 0);
        let cut = |pieces: &mut Vec<Piece<'a>>, start: usize, end: usize| {
            pieces.push(Piece {
                text: &sig[start..end],
                offsets: [
                    saturate(base + units(&sig[..start])),
                    saturate(base + units(&sig[..end])),
                ],
            });
        };
        for (i, c) in sig.char_indices() {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    cut(&mut pieces, start, i);
                    start = i + 1;
                }
                _ => {}
            }
        }
        cut(&mut pieces, start, sig.len());
    }
    (label, pieces)
}

/// The label of a user rule, its head with each run of whitespace collapsed
/// to one space, and its argument patterns as offsets in it.
fn rule(text: &str, rule: &Rule) -> Signature {
    let head = &text[rule.head.clone()];
    let (label, at) = collapsed(head);
    let offset = |byte: usize| {
        let k = byte.saturating_sub(rule.head.start);
        saturate(at.get(k).copied().unwrap_or(at[at.len() - 1]))
    };
    Signature {
        label,
        parameters: rule
            .parameters
            .iter()
            .map(|p| [offset(p.start), offset(p.end)])
            .collect(),
        spread: rule
            .parameters
            .last()
            .is_some_and(|p| text[p.clone()].ends_with("...")),
        documentation: None,
    }
}

/// `text` with each run of whitespace (line breaks included) collapsed to
/// one space.
pub(crate) fn collapse(text: &str) -> String {
    collapsed(text).0
}

/// `text` collapsed as [`collapse`] does, and for each byte offset of `text`
/// (its end included) the UTF-16 length of the label before it.
fn collapsed(text: &str) -> (String, Vec<usize>) {
    let mut label = String::with_capacity(text.len());
    let mut at = vec![0; text.len() + 1];
    let (mut length, mut space) = (0, false);
    for (i, c) in text.char_indices() {
        at[i] = length;
        if c.is_whitespace() {
            if !space {
                label.push(' ');
                length += 1;
            }
            space = true;
        } else {
            label.push(c);
            length += c.len_utf16();
            space = false;
        }
    }
    at[text.len()] = length;
    (label, at)
}

/// The length of `s` in UTF-16 code units.
fn units(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `n` as a `u32`, saturating.
fn saturate(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The label of a docs signature written with `spelling`, as completion's
/// `detail` gives it (§6).
pub(crate) fn label(spelling: &str, sig: &str) -> String {
    format!("{spelling}({sig})")
}
