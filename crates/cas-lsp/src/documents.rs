//! The open documents (CAS-DOC-61 §2): each one's text, its line index and
//! its parse, rebuilt on every change. Lowering is never cached: its ids are
//! valid for one value only (CAS-DOC-60 §4).

use std::collections::HashMap;

use cas_lang::analysis::lines::{Encoding, LineIndex};
use cas_lang::{Parse, parse};
use lsp_types::{TextDocumentContentChangeEvent, Uri};

use crate::convert;

/// One open document.
#[derive(Debug)]
pub(crate) struct Document {
    pub(crate) uri: Uri,
    pub(crate) version: i32,
    pub(crate) text: String,
    pub(crate) index: LineIndex,
    pub(crate) parse: Parse,
}

impl Document {
    pub(crate) fn new(uri: Uri, version: i32, text: String) -> Document {
        Document {
            uri,
            version,
            index: LineIndex::new(&text),
            parse: parse(&text),
            text,
        }
    }

    /// Applies `changes` in order: one without a range replaces the text, one
    /// with a range is an edit through the current index.
    pub(crate) fn change(
        &mut self,
        version: i32,
        changes: Vec<TextDocumentContentChangeEvent>,
        encoding: Encoding,
    ) {
        for change in changes {
            match change.range {
                None => self.text = change.text,
                Some(range) => {
                    let start = convert::offset(&self.index, range.start, encoding);
                    let end = convert::offset(&self.index, range.end, encoding).max(start);
                    self.text.replace_range(start..end, &change.text);
                }
            }
            self.index = LineIndex::new(&self.text);
        }
        self.parse = parse(&self.text);
        self.version = version;
    }
}

/// The open documents, keyed by their URI's text.
#[derive(Debug, Default)]
pub(crate) struct Documents {
    map: HashMap<String, Document>,
}

impl Documents {
    pub(crate) fn open(&mut self, document: Document) {
        self.map.insert(document.uri.as_str().to_owned(), document);
    }

    pub(crate) fn get(&self, uri: &Uri) -> Option<&Document> {
        self.map.get(uri.as_str())
    }

    pub(crate) fn get_mut(&mut self, uri: &Uri) -> Option<&mut Document> {
        self.map.get_mut(uri.as_str())
    }

    pub(crate) fn close(&mut self, uri: &Uri) {
        self.map.remove(uri.as_str());
    }
}
