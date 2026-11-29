//! The language server (CAS-DOC-61 §12) driven in process through
//! `cas_lsp::Server::handle`. The input is split at its first `0xFF` byte:
//! the text before it (cut to 16 KiB, lossy UTF-8) is opened, and the bytes
//! after it are a script read through `Unstructured`: whether `utf-8` is
//! offered, then up to 8 steps, each a full-text edit or a request
//! (codeAction, semanticTokens/full or /range, completion, signatureHelp,
//! hover) at positions near the text (three in four) or anywhere. An empty
//! script runs the default sweep: in both encodings, 16 evenly spaced offsets
//! that cycle through the position-taking requests (offset k, by k mod 5:
//! codeAction at k, semanticTokens/range over offsets k..k+1, completion at
//! k, signatureHelp at k, hover at k), then codeAction over
//! the whole document and semanticTokens/full, each whole-document request
//! at most once per version and at most 32 requests per server. T4: no panic; exactly one
//! response per request, with its id, a result or an error the page names;
//! the negotiated encoding is the one §3 picks; every range the server sends
//! (published diagnostics, a quick fix's diagnostics and its single edit)
//! lies in the current text in that encoding: line below the line count,
//! character at most the line's length, `position(offset(p)) == p`; up to 8
//! quick fixes per input are applied through `didChange`, each followed by a
//! whole-document codeAction that gets its one response. T5: every
//! semantic tokens answer decodes to tokens in order, not overlapping, each
//! of length > 0 within one line of the text (line below the line count,
//! start + length at most the line's length), type < 9 and modifier bits
//! < 8; a range answer's tokens are among the full answer's of the same
//! version (fetched once per version if needed). T6: every completion
//! item's edit lies in the text, its range contains the position (as the
//! server clamps it) and its new text is the label; the first item a
//! session gets is resolved once and keeps its label; every signature's
//! parameter offsets lie in its label, `activeSignature` is below the
//! count, and each `activeParameter` is below the parameter count p, or is
//! p exactly when the argument n (the target's own `cursor`) is >= p and
//! the last parameter is no spread (`...`), or is absent when p = 0. T7:
//! every hover is null or markdown with a range in the text holding the
//! position as the server clamps it (start <= p <= end). Lines
//! and lengths are recomputed from the target's own copy of the text.
#![no_main]

use arbitrary::{Result, Unstructured};
use cas_lang::analysis::cursor::cursor;
use cas_lang::analysis::lines::{Encoding, LineIndex, Position};
use cas_lsp::Server;
use libfuzzer_sys::fuzz_target;
use lsp_server::{Message, Notification, Request, RequestId};
use lsp_types::{
    CodeActionOrCommand, CompletionItem, CompletionResponse, CompletionTextEdit, Hover,
    HoverContents, InitializeResult, MarkupKind, ParameterLabel, PositionEncodingKind,
    PublishDiagnosticsParams, Range, SemanticTokens, SignatureHelp, TextEdit,
};
use serde_json::{Value, json};

/// The longest text an input opens, in bytes.
const TEXT: usize = 16 * 1024;

/// The most steps of a script.
const STEPS: usize = 8;

/// The most requests one server gets.
const REQUESTS: usize = 32;

/// The most quick fixes applied per input.
const FIXES: usize = 8;

/// The longest insert of an edit, in bytes.
const INSERT: usize = 64;

/// The longest new name of a request, in bytes.
const NAME: usize = 32;

/// The offsets of the default sweep.
const SWEEP: usize = 16;

/// The document's URI.
const URI: &str = "file:///fuzz.cas";

/// The error codes CAS-DOC-61 names: not initialized, invalid request,
/// method not found, invalid params.
const ERRORS: [i32; 4] = [-32002, -32600, -32601, -32602];

/// A request the server answers so far: codeAction in T4, semantic tokens
/// in T5, completion and signature help in T6, hover in T7, and each later
/// task adds its own.
#[derive(Clone, Copy, Debug)]
enum Method {
    CodeAction,
    SemanticTokensFull,
    SemanticTokensRange,
    Completion,
    SignatureHelp,
    Hover,
}

impl Method {
    const ALL: [Method; 6] = [
        Method::CodeAction,
        Method::SemanticTokensFull,
        Method::SemanticTokensRange,
        Method::Completion,
        Method::SignatureHelp,
        Method::Hover,
    ];

    /// The requests that take a position or a range, which the default
    /// sweep cycles through.
    const RANGED: [Method; 5] = [
        Method::CodeAction,
        Method::SemanticTokensRange,
        Method::Completion,
        Method::SignatureHelp,
        Method::Hover,
    ];
}

/// A decoded semantic token: line, start, length, type, modifier bits.
type Token = (u32, u32, u32, u32, u32);

/// One step of a script.
enum Step {
    /// The text with `start..end` replaced by `insert`, sent in full.
    Edit { start: Position, end: Position, insert: String },
    /// A request at `pos` (`pos..end` for a range).
    Request {
        method: Method,
        pos: Position,
        end: Position,
        #[expect(dead_code, reason = "read by the rename requests of later tasks")]
        new_name: String,
    },
}

/// A string of at most `max` bytes, cut at a character boundary.
fn string(u: &mut Unstructured, max: usize) -> Result<String> {
    let s: &str = u.arbitrary()?;
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    Ok(s[..end].to_owned())
}

/// Each line's content as a byte range, breaks (`\r\n`, `\n`, `\r`) left out.
fn lines(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        let width = match bytes[i] {
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => 2,
            b'\n' | b'\r' => 1,
            _ => 0,
        };
        if width == 0 {
            i += 1;
        } else {
            out.push((start, i));
            i += width;
            start = i;
        }
    }
    out.push((start, bytes.len()));
    out
}

/// `n` as a `u32`, saturating.
fn saturate(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// An LSP range as JSON.
fn range_json(start: Position, end: Position) -> Value {
    json!({
        "start": { "line": start.line, "character": start.character },
        "end": { "line": end.line, "character": end.character },
    })
}

/// An LSP position as JSON.
fn pos_json(p: Position) -> Value {
    json!({ "line": p.line, "character": p.character })
}

/// An LSP position as a line index one.
fn ours(p: lsp_types::Position) -> Position {
    Position { line: p.line, character: p.character }
}

/// An open document on one server, and the target's own copy of its text.
struct Session {
    server: Server,
    encoding: Encoding,
    text: String,
    index: LineIndex,
    lines: Vec<(usize, usize)>,
    version: i32,
    next_id: i32,
    requests: usize,
    /// The version that got its whole-document request.
    whole: Option<i32>,
    /// The semanticTokens/full answer of a version.
    full: Option<(i32, Vec<Token>)>,
    /// Whether a completion item was resolved.
    resolved: bool,
}

impl Session {
    /// A server through `initialize` (offering `utf-8` or not) and
    /// `initialized`, with `text` open at version 1.
    fn start(utf8_offered: bool, text: String) -> Session {
        let mut session = Session {
            server: Server::new(),
            encoding: Encoding::Utf16,
            index: LineIndex::new(&text),
            lines: lines(&text),
            text,
            version: 1,
            next_id: 1,
            requests: 0,
            whole: None,
            full: None,
            resolved: false,
        };
        let capabilities = if utf8_offered {
            json!({ "general": { "positionEncodings": ["utf-8", "utf-16"] } })
        } else {
            json!({})
        };
        let params = json!({ "processId": null, "capabilities": capabilities });
        let result = session.request("initialize", params).expect("initialize: an error");
        let result: InitializeResult = serde_json::from_value(result).expect("initialize");
        let expected =
            if utf8_offered { PositionEncodingKind::UTF8 } else { PositionEncodingKind::UTF16 };
        assert_eq!(result.capabilities.position_encoding, Some(expected));
        if utf8_offered {
            session.encoding = Encoding::Utf8;
        }
        assert!(session.server.handle(note("initialized", json!({}))).is_empty());
        let item = json!({ "uri": URI, "languageId": "cas", "version": 1, "text": session.text });
        session.notify("textDocument/didOpen", json!({ "textDocument": item }));
        session
    }

    /// The length of `line` in the negotiated encoding, 0 past the last.
    fn line_len(&self, line: u32) -> u32 {
        let Some(&(start, end)) = self.lines.get(line as usize) else {
            return 0;
        };
        let content = &self.text[start..end];
        saturate(match self.encoding {
            Encoding::Utf8 => content.len(),
            Encoding::Utf16 => content.encode_utf16().count(),
        })
    }

    /// The end of the text as a position.
    fn end(&self) -> Position {
        let line = saturate(self.lines.len() - 1);
        Position { line, character: self.line_len(line) }
    }

    /// A position three times in four near the text, else any.
    fn pos(&self, u: &mut Unstructured) -> Result<Position> {
        if u.ratio(3u8, 4u8)? {
            let line = u.int_in_range(0..=saturate(self.lines.len()).saturating_add(1))?;
            let character = u.int_in_range(0..=self.line_len(line).saturating_add(3))?;
            Ok(Position { line, character })
        } else {
            Ok(Position { line: u.arbitrary()?, character: u.arbitrary()? })
        }
    }

    /// One step of a script.
    fn step(&self, u: &mut Unstructured) -> Result<Step> {
        if u.arbitrary()? {
            let start = self.pos(u)?;
            let end = self.pos(u)?;
            Ok(Step::Edit { start, end, insert: string(u, INSERT)? })
        } else {
            let method = Method::ALL[u.choose_index(Method::ALL.len())?];
            let pos = self.pos(u)?;
            let end = self.pos(u)?;
            Ok(Step::Request { method, pos, end, new_name: string(u, NAME)? })
        }
    }

    /// `p` lies in the current text: line below the line count, character
    /// at most the line's length, and on a character boundary.
    fn check_position(&self, p: lsp_types::Position, what: &str) {
        assert!((p.line as usize) < self.lines.len(), "{what}: {p:?} past the last line");
        assert!(p.character <= self.line_len(p.line), "{what}: {p:?} past the line's end");
        let back = self.index.position(self.index.offset(ours(p), self.encoding), self.encoding);
        assert_eq!(back, ours(p), "{what}: {p:?} not on a character boundary");
    }

    fn check_range(&self, r: Range, what: &str) {
        self.check_position(r.start, what);
        self.check_position(r.end, what);
    }

    /// The published diagnostics: this document, this version, in the text.
    fn check_publish(&self, params: Value) {
        let params: PublishDiagnosticsParams =
            serde_json::from_value(params).expect("publishDiagnostics");
        assert_eq!(params.uri.as_str(), URI);
        assert_eq!(params.version, Some(self.version));
        for d in &params.diagnostics {
            self.check_range(d.range, "published diagnostic");
        }
    }

    /// Sends a notification; every message it causes is a publication.
    fn notify(&mut self, method: &str, params: Value) {
        for out in self.server.handle(note(method, params)) {
            match out {
                Message::Notification(n) if n.method == "textDocument/publishDiagnostics" => {
                    self.check_publish(n.params);
                }
                other => panic!("{method}: unexpected {other:?}"),
            }
        }
    }

    /// Sends a request and gives its result, or `None` for one of the named
    /// errors, after checking that exactly one response with its id came.
    fn request(&mut self, method: &str, params: Value) -> Option<Value> {
        self.requests += 1;
        let id = RequestId::from(self.next_id);
        self.next_id += 1;
        let message = Message::Request(Request::new(id.clone(), method.to_owned(), params));
        let mut response = None;
        for out in self.server.handle(message) {
            match out {
                Message::Response(r) => {
                    assert!(response.is_none(), "{method}: a second response");
                    assert_eq!(r.id, id, "{method}: the response's id");
                    response = Some(r);
                }
                Message::Notification(n) if n.method == "textDocument/publishDiagnostics" => {
                    self.check_publish(n.params);
                }
                other => panic!("{method}: unexpected {other:?}"),
            }
        }
        let response = response.unwrap_or_else(|| panic!("{method}: no response"));
        match response.response_result {
            Ok(result) => Some(result),
            Err(e) => {
                assert!(ERRORS.contains(&e.code), "{method}: error {e:?}");
                None
            }
        }
    }

    /// A codeAction over `start..end`; checks every action and gives the
    /// first one's edit.
    fn code_action(&mut self, start: Position, end: Position) -> Option<TextEdit> {
        if self.requests >= REQUESTS {
            return None;
        }
        let range = range_json(start, end);
        let params = json!({
            "textDocument": { "uri": URI },
            "range": range,
            "context": { "diagnostics": [] },
        });
        let result = self.request("textDocument/codeAction", params)?;
        let actions: Option<Vec<CodeActionOrCommand>> =
            serde_json::from_value(result).expect("codeAction");
        let mut first = None;
        for action in actions.into_iter().flatten() {
            let CodeActionOrCommand::CodeAction(action) = action else {
                panic!("codeAction: a command");
            };
            for d in action.diagnostics.iter().flatten() {
                self.check_range(d.range, "quick fix diagnostic");
            }
            let changes = action.edit.and_then(|e| e.changes).expect("quick fix: no edit");
            let mut changes = changes.into_iter();
            let (uri, mut edits) = changes.next().expect("quick fix: no document");
            assert!(changes.next().is_none(), "quick fix: two documents");
            assert_eq!(uri.as_str(), URI);
            assert_eq!(edits.len(), 1, "quick fix: {edits:?}");
            let edit = edits.remove(0);
            self.check_range(edit.range, "quick fix edit");
            let (s, e) = (edit.range.start, edit.range.end);
            assert!((s.line, s.character) <= (e.line, e.character), "quick fix: {edit:?}");
            first.get_or_insert(edit);
        }
        first
    }

    /// The whole-document codeAction, once per version.
    fn whole(&mut self) -> Option<TextEdit> {
        if self.whole == Some(self.version) {
            return None;
        }
        self.whole = Some(self.version);
        let end = self.end();
        self.code_action(Position { line: 0, character: 0 }, end)
    }

    /// Decodes a semantic tokens answer and checks it: in order, not
    /// overlapping, each of length > 0 within one line of the text, type
    /// below 9 and modifier bits below 8.
    fn check_tokens(&self, result: Value, what: &str) -> Vec<Token> {
        let tokens: SemanticTokens =
            serde_json::from_value(result).unwrap_or_else(|e| panic!("{what}: {e}"));
        let mut out = Vec::with_capacity(tokens.data.len());
        let (mut line, mut start) = (0u32, 0u32);
        let mut previous_end: Option<(u32, u32)> = None;
        for t in &tokens.data {
            line =
                line.checked_add(t.delta_line).unwrap_or_else(|| panic!("{what}: line overflow"));
            start = if t.delta_line == 0 {
                start.checked_add(t.delta_start).unwrap_or_else(|| panic!("{what}: start overflow"))
            } else {
                t.delta_start
            };
            let token = (line, start, t.length, t.token_type, t.token_modifiers_bitset);
            assert!(t.length > 0, "{what}: {token:?} is empty");
            assert!((line as usize) < self.lines.len(), "{what}: {token:?} past the last line");
            let end = start.checked_add(t.length);
            assert!(
                end.is_some_and(|end| end <= self.line_len(line)),
                "{what}: {token:?} past the line's end"
            );
            assert!(t.token_type < 9, "{what}: {token:?} has no type of the legend");
            assert!(t.token_modifiers_bitset < 8, "{what}: {token:?}: modifiers past the legend");
            if let Some(previous) = previous_end {
                assert!(previous <= (line, start), "{what}: {token:?} out of order or overlapping");
            }
            previous_end = Some((line, start + t.length));
            out.push(token);
        }
        out
    }

    /// semanticTokens/full, once per version; keeps its tokens.
    fn semantic_full(&mut self) {
        if self.requests >= REQUESTS || self.full.as_ref().is_some_and(|f| f.0 == self.version) {
            return;
        }
        let params = json!({ "textDocument": { "uri": URI } });
        if let Some(result) = self.request("textDocument/semanticTokens/full", params) {
            let tokens = self.check_tokens(result, "semanticTokens/full");
            self.full = Some((self.version, tokens));
        }
    }

    /// semanticTokens/range over `start..end`; its tokens are among the full
    /// answer's of the same version, fetched first if the caps allow.
    fn semantic_range(&mut self, start: Position, end: Position) {
        if self.requests >= REQUESTS {
            return;
        }
        let params = json!({ "textDocument": { "uri": URI }, "range": range_json(start, end) });
        let Some(result) = self.request("textDocument/semanticTokens/range", params) else {
            return;
        };
        let tokens = self.check_tokens(result, "semanticTokens/range");
        self.semantic_full();
        if let Some((version, full)) = &self.full {
            if *version == self.version {
                for t in &tokens {
                    assert!(full.binary_search(t).is_ok(), "range: {t:?} not in the full answer");
                }
            }
        }
    }

    /// A completion at `pos`: each item's edit lies in the text, its range
    /// contains the position as the server clamps it, its new text is the
    /// label. The session's first item is resolved, once.
    fn completion(&mut self, pos: Position) {
        if self.requests >= REQUESTS {
            return;
        }
        let params = json!({ "textDocument": { "uri": URI }, "position": pos_json(pos) });
        let Some(result) = self.request("textDocument/completion", params) else {
            return;
        };
        let answer: Option<CompletionResponse> =
            serde_json::from_value(result).expect("completion");
        let items = match answer {
            Some(CompletionResponse::List(list)) => list.items,
            Some(CompletionResponse::Array(items)) => items,
            None => return,
        };
        let at = self.index.position(self.index.offset(pos, self.encoding), self.encoding);
        let at = (at.line, at.character);
        for item in &items {
            let Some(CompletionTextEdit::Edit(edit)) = &item.text_edit else {
                panic!("completion: {item:?} has no plain edit");
            };
            self.check_range(edit.range, "completion edit");
            let (s, e) = (edit.range.start, edit.range.end);
            let (s, e) = ((s.line, s.character), (e.line, e.character));
            assert!(s <= at && at <= e, "completion: {edit:?} does not hold {pos:?}");
            assert_eq!(edit.new_text, item.label, "completion: {item:?}");
        }
        if let Some(first) = items.into_iter().next() {
            if !self.resolved && self.requests < REQUESTS {
                self.resolved = true;
                let label = first.label.clone();
                let sent = serde_json::to_value(first).expect("completion item");
                if let Some(result) = self.request("completionItem/resolve", sent) {
                    let item: CompletionItem = serde_json::from_value(result).expect("resolve");
                    assert_eq!(item.label, label, "resolve: the label");
                }
            }
        }
    }

    /// A signatureHelp at `pos`: parameter offsets in the label, the active
    /// signature below the count, each active parameter by §7's rule.
    fn signature_help(&mut self, pos: Position) {
        if self.requests >= REQUESTS {
            return;
        }
        let params = json!({ "textDocument": { "uri": URI }, "position": pos_json(pos) });
        let Some(result) = self.request("textDocument/signatureHelp", params) else {
            return;
        };
        let help: Option<SignatureHelp> =
            serde_json::from_value(result).expect("signatureHelp");
        let Some(help) = help else {
            return;
        };
        let offset = self.index.offset(pos, self.encoding);
        let call = cursor(&cas_lang::parse(&self.text), offset).call;
        let n = call.expect("signatureHelp: an answer with no call").argument;
        assert!(!help.signatures.is_empty(), "signatureHelp: no signature");
        let active = help.active_signature.expect("signatureHelp: no activeSignature");
        assert!((active as usize) < help.signatures.len(), "signatureHelp: {active}");
        for s in &help.signatures {
            let label: Vec<u16> = s.label.encode_utf16().collect();
            let parameters = s.parameters.as_deref().unwrap_or_default();
            let mut last = None;
            for p in parameters {
                let ParameterLabel::LabelOffsets([a, b]) = p.label else {
                    panic!("signatureHelp: {p:?} is not offsets");
                };
                assert!(a <= b && (b as usize) <= label.len(), "signatureHelp: {p:?} in {s:?}");
                last = Some(String::from_utf16_lossy(&label[a as usize..b as usize]));
            }
            let p = parameters.len();
            let spread = last.is_some_and(|l| l.ends_with("..."));
            match s.active_parameter {
                None => assert_eq!(p, 0, "signatureHelp: no activeParameter in {s:?}"),
                Some(a) => {
                    let a = a as usize;
                    assert!(
                        a < p || (a == p && n >= p && !spread),
                        "signatureHelp: activeParameter {a} of {p} at argument {n}: {s:?}"
                    );
                }
            }
        }
    }

    /// A hover at `pos`: null, or markdown over a range in the text that
    /// touches the position as the server clamps it.
    fn hover(&mut self, pos: Position) {
        if self.requests >= REQUESTS {
            return;
        }
        let params = json!({ "textDocument": { "uri": URI }, "position": pos_json(pos) });
        let Some(result) = self.request("textDocument/hover", params) else {
            return;
        };
        let hover: Option<Hover> = serde_json::from_value(result).expect("hover");
        let Some(hover) = hover else {
            return;
        };
        let HoverContents::Markup(contents) = &hover.contents else {
            panic!("hover: {:?} is not markup", hover.contents);
        };
        assert_eq!(contents.kind, MarkupKind::Markdown, "hover: {contents:?}");
        let range = hover.range.expect("hover: no range");
        self.check_range(range, "hover");
        let p = self.index.position(self.index.offset(pos, self.encoding), self.encoding);
        let (start, end) = (ours(range.start), ours(range.end));
        assert!(start <= p && p <= end, "hover: {range:?} does not touch {p:?}");
    }

    /// The position of the default sweep's offset `k` in the current text.
    fn sweep_position(&self, k: usize) -> Position {
        let offset = k * self.text.len() / (SWEEP - 1);
        self.index.position(offset, self.encoding)
    }

    /// Replaces the text, sent as a full-text `didChange`.
    fn change(&mut self, text: String) {
        self.version += 1;
        self.index = LineIndex::new(&text);
        self.lines = lines(&text);
        self.text = text;
        let document = json!({ "uri": URI, "version": self.version });
        let changes = json!([{ "text": self.text }]);
        let params = json!({ "textDocument": document, "contentChanges": changes });
        self.notify("textDocument/didChange", params);
    }

    /// The text with `start..end` (in either order, clamped) replaced.
    fn splice(&self, start: Position, end: Position, insert: &str) -> String {
        let a = self.index.offset(start, self.encoding);
        let b = self.index.offset(end, self.encoding);
        let (a, b) = (a.min(b), a.max(b));
        format!("{}{insert}{}", &self.text[..a], &self.text[b..])
    }

    /// Applies `edit` and the first fix each whole-document request after it
    /// gives, while the input's fixes and the server's requests last.
    fn apply_fixes(&mut self, mut edit: Option<TextEdit>, fixes: &mut usize) {
        while let Some(e) = edit {
            if *fixes >= FIXES || self.requests >= REQUESTS {
                return;
            }
            *fixes += 1;
            let text = self.splice(ours(e.range.start), ours(e.range.end), &e.new_text);
            self.change(text);
            edit = self.whole();
        }
    }
}

/// A notification message.
fn note(method: &str, params: Value) -> Message {
    Message::Notification(Notification::new(method.to_owned(), params))
}

/// The script after the text; `Err` only when the bytes run out.
fn script(u: &mut Unstructured, text: String, fixes: &mut usize) -> Result<()> {
    let mut session = Session::start(u.arbitrary()?, text);
    for _ in 0..STEPS {
        if u.is_empty() {
            break;
        }
        match session.step(u)? {
            Step::Edit { start, end, insert } => {
                let text = session.splice(start, end, &insert);
                session.change(text);
            }
            Step::Request { method: Method::CodeAction, pos, end, .. } => {
                let edit = session.code_action(pos, end);
                session.apply_fixes(edit, fixes);
            }
            Step::Request { method: Method::SemanticTokensFull, .. } => session.semantic_full(),
            Step::Request { method: Method::SemanticTokensRange, pos, end, .. } => {
                session.semantic_range(pos, end);
            }
            Step::Request { method: Method::Completion, pos, .. } => session.completion(pos),
            Step::Request { method: Method::SignatureHelp, pos, .. } => {
                session.signature_help(pos);
            }
            Step::Request { method: Method::Hover, pos, .. } => session.hover(pos),
        }
    }
    Ok(())
}

fuzz_target!(|data: &[u8]| {
    let (text, script_bytes) = match data.iter().position(|&b| b == 0xFF) {
        Some(at) => (&data[..at], &data[at + 1..]),
        None => (data, &[][..]),
    };
    let text = String::from_utf8_lossy(&text[..text.len().min(TEXT)]).into_owned();
    let mut fixes = 0;
    if script_bytes.is_empty() {
        // The default sweep, in both encodings.
        for utf8_offered in [false, true] {
            let mut session = Session::start(utf8_offered, text.clone());
            for k in 0..SWEEP {
                let p = session.sweep_position(k);
                match Method::RANGED[k % Method::RANGED.len()] {
                    Method::CodeAction => {
                        let edit = session.code_action(p, p);
                        session.apply_fixes(edit, &mut fixes);
                    }
                    Method::SemanticTokensRange => {
                        let q = session.sweep_position(k + 1);
                        session.semantic_range(p, q);
                    }
                    Method::Completion => session.completion(p),
                    Method::SignatureHelp => session.signature_help(p),
                    Method::Hover => session.hover(p),
                    Method::SemanticTokensFull => unreachable!("not a range-taking request"),
                }
            }
            let edit = session.whole();
            session.apply_fixes(edit, &mut fixes);
            session.semantic_full();
        }
    } else {
        let _ = script(&mut Unstructured::new(script_bytes), text, &mut fixes);
    }
});
