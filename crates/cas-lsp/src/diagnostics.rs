//! Diagnostics (CAS-DOC-61 §4): the parse errors, then lowering's
//! diagnostics, merged by where they start (parse errors first on ties), as
//! LSP diagnostics with source `cas`.

use std::fmt::Debug;
use std::ops::Range;

use cas_lang::analysis::lines::Encoding;
use cas_lang::{Fix, Names, Severity, SyntaxErrorKind, lower};
use lsp_types::{Diagnostic, DiagnosticSeverity, NumberOrString, PublishDiagnosticsParams};

use crate::convert;
use crate::documents::Document;

/// A problem in a document: its bytes, its LSP diagnostic and its fix.
#[derive(Debug)]
pub(crate) struct Problem {
    pub(crate) range: Range<usize>,
    pub(crate) diagnostic: Diagnostic,
    pub(crate) fix: Option<Fix>,
}

/// The problems of `document`, in order of start.
pub(crate) fn problems(document: &Document, encoding: Encoding) -> Vec<Problem> {
    let mut found = Vec::new();
    for e in document.parse.errors() {
        let code = match &e.kind {
            SyntaxErrorKind::Lex(kind) => code(kind),
            SyntaxErrorKind::Parse(kind) => code(kind),
        };
        found.push((
            e.range.clone(),
            DiagnosticSeverity::ERROR,
            code,
            e.to_string(),
            e.fix.clone(),
        ));
    }
    for d in lower(&document.parse, Names::english()).diagnostics {
        let severity = match d.severity {
            Severity::Error => DiagnosticSeverity::ERROR,
            Severity::Note => DiagnosticSeverity::INFORMATION,
        };
        found.push((
            d.range.clone(),
            severity,
            code(&d.kind),
            d.to_string(),
            d.fix,
        ));
    }
    // Stable: on equal starts the parse errors, pushed first, stay first.
    found.sort_by_key(|(range, ..)| range.start);
    found
        .into_iter()
        .map(|(range, severity, code, message, fix)| Problem {
            diagnostic: Diagnostic {
                range: convert::range(&document.index, &range, encoding),
                severity: Some(severity),
                code: Some(NumberOrString::String(code)),
                code_description: None,
                source: Some("cas".to_owned()),
                message,
                related_information: None,
                tags: None,
                data: None,
            },
            range,
            fix,
        })
        .collect()
}

/// The `textDocument/publishDiagnostics` parameters of `document`.
pub(crate) fn publish(document: &Document, encoding: Encoding) -> PublishDiagnosticsParams {
    PublishDiagnosticsParams {
        uri: document.uri.clone(),
        diagnostics: problems(document, encoding)
            .into_iter()
            .map(|p| p.diagnostic)
            .collect(),
        version: Some(document.version),
    }
}

/// A kind's variant name: its `Debug` text up to the first character that
/// cannot be part of a name (`Expected(RParen)` gives `Expected`,
/// `InvalidDigit { radix: 16 }` gives `InvalidDigit`).
fn code(kind: &impl Debug) -> String {
    let text = format!("{kind:?}");
    let end = text
        .find(|c: char| !c.is_alphanumeric() && c != '_')
        .unwrap_or(text.len());
    text[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use cas_lang::{LexErrorKind, LowerErrorKind, ParseErrorKind, SyntaxKind};

    use super::code;

    #[test]
    fn codes_are_variant_names() {
        let found = [
            code(&LexErrorKind::UnterminatedString),
            code(&LexErrorKind::InvalidDigit { radix: 16 }),
            code(&ParseErrorKind::Expected(SyntaxKind::RParen)),
            code(&LowerErrorKind::ReservedName("sin".to_owned())),
            code(&LowerErrorKind::ProductReading("x*(y)".to_owned())),
        ];
        assert_eq!(
            found,
            [
                "UnterminatedString",
                "InvalidDigit",
                "Expected",
                "ReservedName",
                "ProductReading"
            ]
        );
    }
}
