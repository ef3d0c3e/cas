//! The language server (CAS-DOC-61 §12) driven in process through
//! `cas_lsp::Server::handle`. The input is split at its first `0xFF` byte:
//! the text before it (cut to 16 KiB, lossy UTF-8) is opened, and the bytes
//! after it are a script read through `Unstructured`: whether `utf-8` is
//! offered, then up to 8 steps, each a full-text edit or a request
//! (codeAction, semanticTokens/full or /range, completion, signatureHelp,
//! hover, documentSymbol, definition, references, prepareRename, rename) at
//! positions near the text (three in four) or anywhere. An empty script runs
//! the default sweep: in both encodings, 16 evenly spaced offsets that cycle
//! through the position-taking requests (offset k, by k mod 9: codeAction at
//! k, semanticTokens/range over offsets k..k+1, completion, signatureHelp,
//! hover, definition, references, prepareRename at k, rename at k to a fixed
//! name), then codeAction over the whole document, semanticTokens/full and
//! documentSymbol, each whole-document request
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
//! position as the server clamps it (start <= p <= end). T8: every
//! document symbol's range and selectionRange (children's too) lie in the
//! text, the selectionRange inside the range and a child inside its parent;
//! every definition and reference location, and the prepareRename range,
//! lies in the text; references alternate includeDeclaration; only rename
//! may answer RequestFailed (-32803), and its edits lie in the text, sorted
//! and not overlapping, each with the new name as its text and over a name
//! that `cas_lang::name` reads as the one at the position. Lines
//! and lengths are recomputed from the target's own copy of the text.
//!
//! T7 (CAS-DOC-61 §22): the server runs code inline (`Runs { inline: true }`)
//! under `lang_session`'s limits (recursion 200, iterations 256, match steps
//! 20 000, number bits 4096) and a 100 ms watchdog per run. Scripts also
//! send `cas/run` (whole or over a range), `workspace/executeCommand`
//! `cas.run` (`[uri]` or `[uri, range]`), `cas/symbols`, `cas/reset` and
//! inlay hints, and steps `cas/interrupt`, `$/cancelRequest` (of a pending
//! request, or of no one's id) and a settle; at most 4 runs per server, every
//! script ends with a settle, after which nothing is pending. The utf-8
//! session offers `workspace/inlayHint/refresh`, each answered with null;
//! its default sweep ends with inlay hints over the document and
//! `cas/symbols`, with no run (a run there took INITED past 300 s). Exactly one response per request,
//! a cancelled run's too; -32800 only for a run the target cancelled, its
//! data a run result. Each run result has the request's version, statement
//! ranges ordered by start inside the text that ran (the whole document or
//! the requested slice, of the version the request saw), message and fix
//! ranges in that version, statuses among ran, skipped, interrupted and
//! notRun, and `stopped` "interrupted" exactly when some status is
//! interrupted or notRun, else null. Every hint position lies in the current
//! text, and hints come only when the current version is the last report's
//! (tracked from run answers in report order, cleared by a reset's answer);
//! `cas/symbols` answers that version (null before any or after a reset),
//! with a range, in the text, only when it is the current one. A settle
//! that saw a stopped run is followed by an answered request (`cas/symbols`
//! if the script ends there).
//!
//! T9 (CAS-DOC-63 §7): scripts also step `cas/plot`, its ids the last run
//! answer's graphics ids or small ints (sometimes none or 65), its version
//! that run's or the current one, its window from the bytes (x and y finite,
//! mostly ordered, sometimes empty or reversed, y null half the time; z
//! drawn after them, null half the time, else like y but sometimes with a
//! NaN or infinite end, which JSON sends as null); at most 4 plots per
//! server, pending like a run. A result has the request's version and one
//! graphic per id in ids order, each with its id and an `error` string or a
//! `view` object and an `items` array; an error is -32801, -32602 (exactly
//! when ids are empty or over 64 or x, y or z (when not null) is empty or
//! non-finite), -32800
//! "the plot was cancelled" (a plot cancelled, interrupted or reset while
//! pending, or stopped by the watchdog, which the target cannot see) or
//! -32603.
#![no_main]

use std::collections::BTreeMap;
use std::time::Duration;

use arbitrary::{Result, Unstructured};
use cas_lang::Limits;
use cas_lang::analysis::cursor::{CursorKind, cursor};
use cas_lang::analysis::lines::{Encoding, LineIndex, Position};
use cas_lsp::{Runs, Server};
use libfuzzer_sys::fuzz_target;
use lsp_server::{Message, Notification, Request, RequestId, Response};
use lsp_types::{
    CodeActionOrCommand, CompletionItem, CompletionResponse, CompletionTextEdit, DocumentSymbol,
    DocumentSymbolResponse, GotoDefinitionResponse, Hover, HoverContents, InitializeResult,
    InlayHint, Location, MarkupKind, ParameterLabel, PositionEncodingKind, PrepareRenameResponse,
    PublishDiagnosticsParams, Range, SemanticTokens, SignatureHelp, TextEdit, WorkspaceEdit,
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

/// RequestFailed, which only rename answers (a refusal, CAS-DOC-61 §9).
const REQUEST_FAILED: i32 = -32803;

/// RequestCanceled, which only a run the target cancelled answers (§18).
const CANCELLED: i32 = -32800;

/// ContentModified: a stale cas/plot (CAS-DOC-63 §7).
const STALE: i32 = -32801;

/// InvalidParams: a cas/plot window or ids refused (CAS-DOC-63 §7).
const INVALID: i32 = -32602;

/// InternalError: a cas/plot whose worker panicked (CAS-DOC-63 §7).
const FAILED: i32 = -32603;

/// The most cas/plot requests one server gets.
const PLOTS: usize = 4;

/// The most ids one cas/plot may ask for (CAS-DOC-63 §7).
const PLOT_IDS: usize = 64;

/// The new name of the default sweep's renames.
const RENAMED: &str = "renamed";

/// The most run jobs one server gets.
const RUNS: usize = 4;

/// Each run is interrupted after this long (`lang_session`'s watchdog).
const RUN_TIME: Duration = Duration::from_millis(100);

/// A request the server answers so far: codeAction in T4, semantic tokens
/// in T5, completion and signature help in T6, hover in T7, document
/// symbols, definition, references and rename in T8; runs, symbols, reset
/// and inlay hints in phase T7.
#[derive(Clone, Copy, Debug)]
enum Method {
    CodeAction,
    SemanticTokensFull,
    SemanticTokensRange,
    Completion,
    SignatureHelp,
    Hover,
    DocumentSymbol,
    Definition,
    References,
    PrepareRename,
    Rename,
    /// `cas/run` over the whole document.
    Run,
    /// `cas/run` over `pos..end`.
    RunRange,
    /// `workspace/executeCommand` `cas.run`, `[uri]` or `[uri, pos..end]`.
    ExecuteRun,
    /// `cas/symbols`.
    Symbols,
    /// `cas/reset`.
    Reset,
    /// `textDocument/inlayHint` over `pos..end`.
    InlayHint,
}

impl Method {
    const ALL: [Method; 17] = [
        Method::CodeAction,
        Method::SemanticTokensFull,
        Method::SemanticTokensRange,
        Method::Completion,
        Method::SignatureHelp,
        Method::Hover,
        Method::DocumentSymbol,
        Method::Definition,
        Method::References,
        Method::PrepareRename,
        Method::Rename,
        Method::Run,
        Method::RunRange,
        Method::ExecuteRun,
        Method::Symbols,
        Method::Reset,
        Method::InlayHint,
    ];

    /// The requests that take a position or a range, which the default
    /// sweep cycles through.
    const RANGED: [Method; 9] = [
        Method::CodeAction,
        Method::SemanticTokensRange,
        Method::Completion,
        Method::SignatureHelp,
        Method::Hover,
        Method::Definition,
        Method::References,
        Method::PrepareRename,
        Method::Rename,
    ];
}

/// A decoded semantic token: line, start, length, type, modifier bits.
type Token = (u32, u32, u32, u32, u32);

/// One step of a script.
enum Step {
    /// The text with `start..end` replaced by `insert`, sent in full.
    Edit { start: Position, end: Position, insert: String },
    /// A request at `pos` (`pos..end` for a range); `ranged`: whether an
    /// `ExecuteRun` passes the range.
    Request {
        method: Method,
        pos: Position,
        end: Position,
        new_name: String,
        ranged: bool,
    },
    /// `cas/interrupt` of the document.
    Interrupt,
    /// `$/cancelRequest` of the pending request `which` picks, or of an id
    /// no request has.
    Cancel { which: u8 },
    /// `Server::settle`.
    Settle,
    /// `cas/plot` of `ids` at `version` over `x`, `y` and `z` (null when none).
    Plot { version: i32, ids: Vec<i64>, x: [f64; 2], y: Option<[f64; 2]>, z: Option<[f64; 2]> },
}

/// A request the server answers later, or may.
enum Pending {
    Run(Run),
    Reset,
    Plot(Plot),
}

/// A plot not answered yet: what it asked for, and whether its params are
/// ones §7 refuses.
struct Plot {
    version: i32,
    ids: Vec<i64>,
    invalid: bool,
}

/// A run not answered yet: the version it saw, that version's text, and
/// the byte range that runs.
struct Run {
    version: i32,
    text: String,
    index: LineIndex,
    lines: Vec<(usize, usize)>,
    slice: (usize, usize),
    cancelled: bool,
}

/// The limits and watchdog of every run: `lang_session`'s.
fn runs() -> Runs {
    let mut limits = Limits::default();
    limits.recursion = 200;
    limits.iterations = 256;
    limits.match_steps = 20_000;
    limits.number_bits = 1 << 12;
    Runs { inline: true, limits: Some(limits), time: Some(RUN_TIME) }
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

/// The length of `line` of `text` in `encoding`, 0 past the last.
fn text_line_len(text: &str, lines: &[(usize, usize)], encoding: Encoding, line: u32) -> u32 {
    let Some(&(start, end)) = lines.get(line as usize) else {
        return 0;
    };
    let content = &text[start..end];
    saturate(match encoding {
        Encoding::Utf8 => content.len(),
        Encoding::Utf16 => content.encode_utf16().count(),
    })
}

/// `p` lies in `text`: line below the line count, character at most the
/// line's length, and on a character boundary.
fn position_in(
    text: &str,
    index: &LineIndex,
    lines: &[(usize, usize)],
    encoding: Encoding,
    p: lsp_types::Position,
    what: &str,
) {
    assert!((p.line as usize) < lines.len(), "{what}: {p:?} past the last line");
    let len = text_line_len(text, lines, encoding, p.line);
    assert!(p.character <= len, "{what}: {p:?} past the line's end");
    let back = index.position(index.offset(ours(p), encoding), encoding);
    assert_eq!(back, ours(p), "{what}: {p:?} not on a character boundary");
}

impl Run {
    /// `r` lies in the text of the version that ran.
    fn check_range(&self, r: Range, encoding: Encoding, what: &str) {
        position_in(&self.text, &self.index, &self.lines, encoding, r.start, what);
        position_in(&self.text, &self.index, &self.lines, encoding, r.end, what);
    }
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
    /// The version that got its documentSymbol request.
    outlined: Option<i32>,
    /// The includeDeclaration of the next references request.
    include_declaration: bool,
    /// The run jobs sent.
    runs: usize,
    /// The runs and resets not answered yet, by id.
    pending: BTreeMap<i32, Pending>,
    /// The version of the last report (a run's answer), none after a reset.
    report: Option<i32>,
    /// Whether the client offered `workspace/inlayHint/refresh`.
    refresh: bool,
    /// Whether a run answer since the last request was stopped.
    stopped: bool,
    /// The plots sent.
    plots: usize,
    /// The version and graphics ids of the last run answer.
    graphics: Option<(i32, Vec<i64>)>,
}

impl Session {
    /// A server through `initialize` (offering `utf-8` or not) and
    /// `initialized`, with `text` open at version 1.
    fn start(utf8_offered: bool, text: String) -> Session {
        let mut session = Session {
            server: Server::with_runs(runs()),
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
            outlined: None,
            include_declaration: true,
            runs: 0,
            pending: BTreeMap::new(),
            report: None,
            refresh: utf8_offered,
            stopped: false,
            plots: 0,
            graphics: None,
        };
        let capabilities = if utf8_offered {
            json!({
                "general": { "positionEncodings": ["utf-8", "utf-16"] },
                "workspace": { "inlayHint": { "refreshSupport": true } },
            })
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
        text_line_len(&self.text, &self.lines, self.encoding, line)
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
        match u.int_in_range(0u8..=3)? {
            0 => {
                let start = self.pos(u)?;
                let end = self.pos(u)?;
                Ok(Step::Edit { start, end, insert: string(u, INSERT)? })
            }
            1 | 2 => {
                let method = Method::ALL[u.choose_index(Method::ALL.len())?];
                let pos = self.pos(u)?;
                let end = self.pos(u)?;
                let new_name = string(u, NAME)?;
                Ok(Step::Request { method, pos, end, new_name, ranged: u.arbitrary()? })
            }
            _ => Ok(match u.int_in_range(0u8..=3)? {
                0 => Step::Interrupt,
                1 => Step::Cancel { which: u.arbitrary()? },
                2 => Step::Settle,
                _ => self.plot_step(u)?,
            }),
        }
    }

    /// A `cas/plot` step: the last run's ids and version when there are
    /// some and the bytes say so, else small ints (sometimes none or more
    /// than 64) and either version; a finite window, mostly ordered, then
    /// a view z, null half the time, sometimes with a non-finite end.
    fn plot_step(&self, u: &mut Unstructured) -> Result<Step> {
        let (version, ids) = match &self.graphics {
            Some((version, ids)) if !ids.is_empty() && u.ratio(3u8, 4u8)? => {
                let n = u.int_in_range(1..=ids.len())?;
                let skip = usize::from(u.arbitrary::<u8>()?);
                (*version, ids.iter().copied().cycle().skip(skip).take(n).collect())
            }
            _ => {
                let version = match &self.graphics {
                    Some((version, _)) if u.arbitrary()? => *version,
                    _ => self.version,
                };
                let n = match u.int_in_range(0u8..=15)? {
                    0 => 0,
                    1 => PLOT_IDS + 1,
                    n => n as usize,
                };
                let mut ids = Vec::with_capacity(n);
                for _ in 0..n {
                    ids.push(i64::from(u.int_in_range(0u8..=8)?));
                }
                (version, ids)
            }
        };
        let x = interval(u)?;
        let y = if u.arbitrary()? { Some(interval(u)?) } else { None };
        let z = if u.arbitrary()? {
            let mut z = interval(u)?;
            if u.ratio(1u8, 8u8)? {
                let end = usize::from(u.arbitrary::<bool>()?);
                z[end] = *u.choose(&[f64::NAN, f64::INFINITY, f64::NEG_INFINITY])?;
            }
            Some(z)
        } else {
            None
        };
        Ok(Step::Plot { version, ids, x, y, z })
    }

    /// `p` lies in the current text: line below the line count, character
    /// at most the line's length, and on a character boundary.
    fn check_position(&self, p: lsp_types::Position, what: &str) {
        position_in(&self.text, &self.index, &self.lines, self.encoding, p, what);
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
        self.stopped = false;
        let id = RequestId::from(self.next_id);
        self.next_id += 1;
        let message = Message::Request(Request::new(id.clone(), method.to_owned(), params));
        let out = self.server.handle(message);
        let response = self.receive(out, Some(&id), method);
        let response = response.unwrap_or_else(|| panic!("{method}: no response"));
        match response.response_result {
            Ok(result) => Some(result),
            Err(e) => {
                let refusal = method == "textDocument/rename" && e.code == REQUEST_FAILED;
                assert!(ERRORS.contains(&e.code) || refusal, "{method}: error {e:?}");
                None
            }
        }
    }

    /// Routes what the server sent for `what`: publications checked,
    /// refreshes answered with null, a pending run's or reset's response
    /// checked; gives the one response with id `now`.
    fn receive(
        &mut self,
        out: Vec<Message>,
        now: Option<&RequestId>,
        what: &str,
    ) -> Option<Response> {
        let mut response = None;
        for message in out {
            match message {
                Message::Response(r) if now == Some(&r.id) => {
                    assert!(response.is_none(), "{what}: a second response");
                    response = Some(r);
                }
                Message::Response(r) => self.answered(r),
                Message::Notification(n) if n.method == "textDocument/publishDiagnostics" => {
                    self.check_publish(n.params);
                }
                Message::Request(r)
                    if self.refresh && r.method == "workspace/inlayHint/refresh" =>
                {
                    let answer = Message::Response(Response::new_ok(r.id, Value::Null));
                    let out = self.server.handle(answer);
                    assert!(out.is_empty(), "refresh answer: unexpected {out:?}");
                }
                other => panic!("{what}: unexpected {other:?}"),
            }
        }
        response
    }

    /// The response to a pending run or reset, its only one: a run's
    /// result (or a cancelled run's data) checked and its version the last
    /// report's; a reset's null clears the last report.
    fn answered(&mut self, r: Response) {
        let key = self.pending.keys().copied().find(|&k| RequestId::from(k) == r.id);
        let key = key.unwrap_or_else(|| panic!("a response to no pending request: {r:?}"));
        match self.pending.remove(&key) {
            Some(Pending::Reset) => match r.response_result {
                Ok(result) => {
                    assert_eq!(result, Value::Null, "cas/reset: a result");
                    self.report = None;
                }
                Err(e) => assert!(ERRORS.contains(&e.code), "cas/reset: error {e:?}"),
            },
            Some(Pending::Plot(plot)) => Self::check_plot(&plot, r),
            Some(Pending::Run(run)) => {
                let (result, cancelled) = match r.response_result {
                    Ok(result) => (result, false),
                    Err(e) if e.code == CANCELLED => {
                        assert!(run.cancelled, "cas/run: {e:?} for a run not cancelled");
                        assert_eq!(e.message, "the run was cancelled", "cas/run: {e:?}");
                        (e.data.expect("cancelled run: no data"), true)
                    }
                    Err(e) => {
                        assert!(ERRORS.contains(&e.code), "cas/run: error {e:?}");
                        return;
                    }
                };
                let stopped = self.check_run(&run, &result);
                assert!(stopped || !cancelled, "cas/run: cancelled but not stopped: {result}");
                self.stopped |= stopped;
                self.report = Some(run.version);
                self.graphics = Some((run.version, graphics_ids(&result)));
            }
            None => unreachable!("a pending key"),
        }
    }

    /// A run result (§17): the request's version; statement ranges ordered
    /// by start inside the slice that ran, message and fix ranges in that
    /// version's text, each status one of §17's, `stopped` "interrupted"
    /// exactly when a status is interrupted or notRun. Gives whether stopped.
    fn check_run(&self, run: &Run, result: &Value) -> bool {
        assert_eq!(result["version"], json!(run.version), "cas/run: version in {result}");
        let statements = result["statements"].as_array().expect("cas/run: no statements");
        let mut stopped = false;
        let mut previous = run.slice.0;
        for s in statements {
            let range: Range =
                serde_json::from_value(s["range"].clone()).expect("cas/run: statement range");
            run.check_range(range, self.encoding, "run statement");
            let a = run.index.offset(ours(range.start), self.encoding);
            let b = run.index.offset(ours(range.end), self.encoding);
            assert!(
                run.slice.0 <= a && a <= b && b <= run.slice.1,
                "cas/run: {range:?} not inside {:?}",
                run.slice
            );
            assert!(previous <= a, "cas/run: {range:?} out of order");
            previous = a;
            match s["status"].as_str() {
                Some("ran" | "skipped") => {}
                Some("interrupted" | "notRun") => stopped = true,
                other => panic!("cas/run: status {other:?}"),
            }
            for m in s["messages"].as_array().expect("cas/run: no messages") {
                let range: Range =
                    serde_json::from_value(m["range"].clone()).expect("cas/run: message range");
                run.check_range(range, self.encoding, "run message");
                let fix = &m["fix"];
                if !fix.is_null() {
                    let range: Range =
                        serde_json::from_value(fix["range"].clone()).expect("cas/run: fix range");
                    run.check_range(range, self.encoding, "run fix");
                    assert!(fix["newText"].is_string(), "cas/run: fix {fix}");
                }
            }
        }
        let expected = if stopped { json!("interrupted") } else { Value::Null };
        assert_eq!(result["stopped"], expected, "cas/run: stopped in {result}");
        stopped
    }

    /// A cas/plot answer (CAS-DOC-63 §7): a result with the request's
    /// version and one graphic per id in ids order, each its id with an
    /// `error` string or a `view` object and an `items` array; or an error
    /// §7 names, -32602 exactly for refused params, -32800 with its
    /// message (a cancel, an interrupt, a reset or the watchdog stopped it).
    fn check_plot(plot: &Plot, r: Response) {
        match r.response_result {
            Ok(result) => {
                assert!(!plot.invalid, "cas/plot: a result for refused params: {result}");
                assert_eq!(result["version"], json!(plot.version), "cas/plot: version in {result}");
                let graphics = result["graphics"].as_array().expect("cas/plot: no graphics");
                assert_eq!(graphics.len(), plot.ids.len(), "cas/plot: graphics in {result}");
                for (g, id) in graphics.iter().zip(&plot.ids) {
                    assert_eq!(g["id"], json!(id), "cas/plot: ids order in {result}");
                    let error = g["error"].is_string();
                    let drawn = g["view"].is_object() && g["items"].is_array();
                    assert!(error || drawn, "cas/plot: graphic {g}");
                }
            }
            // The watchdog stops a slow plot too, so `plot.cancelled` is not required.
            Err(e) if e.code == CANCELLED => {
                assert_eq!(e.message, "the plot was cancelled", "cas/plot: {e:?}");
            }
            Err(e) if e.code == INVALID => {
                assert!(plot.invalid, "cas/plot: {e:?} for valid params");
            }
            Err(e) => assert!([STALE, FAILED].contains(&e.code), "cas/plot: error {e:?}"),
        }
    }

    /// `cas/plot` of `ids` at `version` over `x`, `y`, `z`, within the caps.
    fn plot(
        &mut self,
        version: i32,
        ids: Vec<i64>,
        x: [f64; 2],
        y: Option<[f64; 2]>,
        z: Option<[f64; 2]>,
    ) {
        if self.requests >= REQUESTS || self.plots >= PLOTS {
            return;
        }
        self.plots += 1;
        // §7: a range is refused when an end is not finite or it is empty.
        let refused = |r: [f64; 2]| !(r[0].is_finite() && r[1].is_finite() && r[0] < r[1]);
        let invalid = ids.is_empty()
            || ids.len() > PLOT_IDS
            || refused(x)
            || y.is_some_and(refused)
            || z.is_some_and(refused);
        let params = json!({
            "textDocument": { "uri": URI },
            "version": version,
            "ids": ids,
            "window": { "x": x, "y": y, "z": z },
        });
        let plot = Plot { version, ids, invalid };
        self.send("cas/plot", params, Pending::Plot(plot));
    }

    /// Sends a run, a reset or a plot, answered at once or by a later settle.
    fn send(&mut self, method: &str, params: Value, pending: Pending) {
        self.requests += 1;
        self.stopped = false;
        let id = self.next_id;
        self.next_id += 1;
        self.pending.insert(id, pending);
        let request = Request::new(RequestId::from(id), method.to_owned(), params);
        let message = Message::Request(request);
        let out = self.server.handle(message);
        self.receive(out, None, method);
    }

    /// A run job over the whole document or `range`: `cas/run`, or
    /// `workspace/executeCommand` `cas.run` when `command`; within the caps.
    fn run(&mut self, range: Option<(Position, Position)>, command: bool) {
        if self.requests >= REQUESTS || self.runs >= RUNS {
            return;
        }
        self.runs += 1;
        // The slice as the server cuts it (server.rs `job`).
        let slice = match range {
            None => (0, self.text.len()),
            Some((start, end)) => {
                let a = self.index.offset(start, self.encoding);
                let b = self.index.offset(end, self.encoding);
                (a, b.max(a))
            }
        };
        let range = range.map(|(start, end)| range_json(start, end));
        let (method, params) = if command {
            let arguments: Vec<Value> = std::iter::once(json!(URI)).chain(range).collect();
            ("workspace/executeCommand", json!({ "command": "cas.run", "arguments": arguments }))
        } else {
            ("cas/run", json!({ "textDocument": { "uri": URI }, "range": range }))
        };
        let run = Run {
            version: self.version,
            text: self.text.clone(),
            index: LineIndex::new(&self.text),
            lines: self.lines.clone(),
            slice,
            cancelled: false,
        };
        self.send(method, params, Pending::Run(run));
    }

    /// `cas/reset`, within the cap.
    fn reset(&mut self) {
        if self.requests >= REQUESTS {
            return;
        }
        self.send("cas/reset", json!({ "textDocument": { "uri": URI } }), Pending::Reset);
    }

    /// `$/cancelRequest` of the pending request `which` picks (a run is
    /// then cancelled; a reset is not withdrawn), or of id 0, no one's.
    fn cancel(&mut self, which: u8) {
        let ids: Vec<i32> = self.pending.keys().copied().collect();
        let id = ids.get(which as usize % (ids.len() + 1)).copied().unwrap_or(0);
        if let Some(Pending::Run(run)) = self.pending.get_mut(&id) {
            run.cancelled = true;
        }
        self.notify("$/cancelRequest", json!({ "id": id }));
    }

    /// `cas/interrupt` of the document, which may cancel any pending plot.
    fn interrupt(&mut self) {
        self.notify("cas/interrupt", json!({ "textDocument": { "uri": URI } }));
    }

    /// `Server::settle`: every queued job answered.
    fn settle(&mut self) {
        let out = self.server.settle();
        self.receive(out, None, "settle");
    }

    /// The end of a script: a settle, after which nothing is pending, then
    /// one `cas/symbols` when a stopped run was the last answer.
    fn finish(&mut self) {
        self.settle();
        let left: Vec<i32> = self.pending.keys().copied().collect();
        assert!(left.is_empty(), "pending after the last settle: {left:?}");
        if self.stopped {
            self.symbols();
        }
    }

    /// `cas/symbols` (§17): the last report's version, null before any or
    /// after a reset; a range only when that version is the current one,
    /// in the text.
    fn symbols(&mut self) {
        if self.requests >= REQUESTS {
            return;
        }
        let params = json!({ "textDocument": { "uri": URI } });
        let Some(result) = self.request("cas/symbols", params) else {
            return;
        };
        let version: Option<i32> =
            serde_json::from_value(result["version"].clone()).expect("cas/symbols: version");
        assert_eq!(version, self.report, "cas/symbols: version in {result}");
        for d in result["definitions"].as_array().expect("cas/symbols: no definitions") {
            if d["range"].is_null() {
                continue;
            }
            assert_eq!(self.report, Some(self.version), "cas/symbols: a stale range in {d}");
            let range: Range =
                serde_json::from_value(d["range"].clone()).expect("cas/symbols: range");
            self.check_range(range, "cas/symbols range");
        }
    }

    /// Inlay hints over `start..end` (§19): each position in the text,
    /// none unless the current version is the last report's.
    fn inlay_hint(&mut self, start: Position, end: Position) {
        if self.requests >= REQUESTS {
            return;
        }
        let params = json!({ "textDocument": { "uri": URI }, "range": range_json(start, end) });
        let Some(result) = self.request("textDocument/inlayHint", params) else {
            return;
        };
        let hints: Option<Vec<InlayHint>> = serde_json::from_value(result).expect("inlayHint");
        let hints = hints.unwrap_or_default();
        assert!(
            hints.is_empty() || self.report == Some(self.version),
            "inlayHint: hints of version {:?} at {}",
            self.report,
            self.version
        );
        for h in &hints {
            self.check_position(h.position, "inlay hint");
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

    /// `inner` lies inside `outer`.
    fn check_inside(inner: Range, outer: Range, what: &str) {
        let key = |p: lsp_types::Position| (p.line, p.character);
        assert!(
            key(outer.start) <= key(inner.start) && key(inner.end) <= key(outer.end),
            "{what}: {inner:?} not inside {outer:?}"
        );
    }

    /// One document symbol in the text, its selectionRange inside its range,
    /// each child inside it.
    fn check_symbol(&self, symbol: &DocumentSymbol) {
        self.check_range(symbol.range, "documentSymbol range");
        self.check_range(symbol.selection_range, "documentSymbol selectionRange");
        Self::check_inside(symbol.selection_range, symbol.range, "documentSymbol selectionRange");
        for child in symbol.children.iter().flatten() {
            self.check_symbol(child);
            Self::check_inside(child.range, symbol.range, "documentSymbol child");
        }
    }

    /// documentSymbol, once per version: every entry checked.
    fn document_symbol(&mut self) {
        if self.requests >= REQUESTS || self.outlined == Some(self.version) {
            return;
        }
        self.outlined = Some(self.version);
        let params = json!({ "textDocument": { "uri": URI } });
        let Some(result) = self.request("textDocument/documentSymbol", params) else {
            return;
        };
        let answer: Option<DocumentSymbolResponse> =
            serde_json::from_value(result).expect("documentSymbol");
        match answer {
            Some(DocumentSymbolResponse::Nested(symbols)) => {
                for s in &symbols {
                    self.check_symbol(s);
                }
            }
            // An empty list reads as the flat form first.
            Some(DocumentSymbolResponse::Flat(flat)) => {
                assert!(flat.is_empty(), "documentSymbol: a flat answer");
            }
            None => {}
        }
    }

    /// Locations in this document and in the text.
    fn check_locations(&self, locations: &[Location], what: &str) {
        for l in locations {
            assert_eq!(l.uri.as_str(), URI, "{what}: {l:?}");
            self.check_range(l.range, what);
        }
    }

    /// A definition at `pos`: null or locations in the text.
    fn definition(&mut self, pos: Position) {
        if self.requests >= REQUESTS {
            return;
        }
        let params = json!({ "textDocument": { "uri": URI }, "position": pos_json(pos) });
        let Some(result) = self.request("textDocument/definition", params) else {
            return;
        };
        let answer: Option<GotoDefinitionResponse> =
            serde_json::from_value(result).expect("definition");
        match answer {
            Some(GotoDefinitionResponse::Array(locations)) => {
                self.check_locations(&locations, "definition");
            }
            Some(GotoDefinitionResponse::Scalar(location)) => {
                self.check_locations(&[location], "definition");
            }
            Some(GotoDefinitionResponse::Link(_)) => panic!("definition: links"),
            None => {}
        }
    }

    /// References at `pos`, includeDeclaration alternating: null or
    /// locations in the text.
    fn references(&mut self, pos: Position) {
        if self.requests >= REQUESTS {
            return;
        }
        let include = self.include_declaration;
        self.include_declaration = !include;
        let params = json!({
            "textDocument": { "uri": URI },
            "position": pos_json(pos),
            "context": { "includeDeclaration": include },
        });
        let Some(result) = self.request("textDocument/references", params) else {
            return;
        };
        let answer: Option<Vec<Location>> = serde_json::from_value(result).expect("references");
        self.check_locations(&answer.unwrap_or_default(), "references");
    }

    /// A prepareRename at `pos`: null or a range in the text.
    fn prepare_rename(&mut self, pos: Position) {
        if self.requests >= REQUESTS {
            return;
        }
        let params = json!({ "textDocument": { "uri": URI }, "position": pos_json(pos) });
        let Some(result) = self.request("textDocument/prepareRename", params) else {
            return;
        };
        let answer: Option<PrepareRenameResponse> =
            serde_json::from_value(result).expect("prepareRename");
        match answer {
            Some(
                PrepareRenameResponse::Range(range)
                | PrepareRenameResponse::RangeWithPlaceholder { range, .. },
            ) => self.check_range(range, "prepareRename"),
            Some(PrepareRenameResponse::DefaultBehavior { .. }) => {
                panic!("prepareRename: default behavior")
            }
            None => {}
        }
    }

    /// A rename at `pos` to `new_name`: a refusal, null, or edits of this
    /// document in the text, sorted, not overlapping, each writing
    /// `new_name` over a name read as the one at the position.
    fn rename(&mut self, pos: Position, new_name: &str) {
        if self.requests >= REQUESTS {
            return;
        }
        let params = json!({
            "textDocument": { "uri": URI },
            "position": pos_json(pos),
            "newName": new_name,
        });
        let Some(result) = self.request("textDocument/rename", params) else {
            return;
        };
        let answer: Option<WorkspaceEdit> = serde_json::from_value(result).expect("rename");
        let Some(answer) = answer else {
            return;
        };
        assert!(answer.document_changes.is_none(), "rename: documentChanges");
        let changes = answer.changes.expect("rename: no changes");
        let mut changes = changes.into_iter();
        let (uri, edits) = changes.next().expect("rename: no document");
        assert!(changes.next().is_none(), "rename: two documents");
        assert_eq!(uri.as_str(), URI);
        if edits.is_empty() {
            return;
        }
        let offset = self.index.offset(pos, self.encoding);
        let at = match cursor(&cas_lang::parse(&self.text), offset).kind {
            CursorKind::Name { range } | CursorKind::Type { range } => range,
            other => panic!("rename: edits with no name at {pos:?}: {other:?}"),
        };
        let old = cas_lang::name(&self.text[at]).into_owned();
        let key = |p: lsp_types::Position| (p.line, p.character);
        let mut previous: Option<lsp_types::Position> = None;
        for edit in &edits {
            self.check_range(edit.range, "rename edit");
            assert_eq!(edit.new_text, new_name, "rename: {edit:?}");
            let (s, e) = (edit.range.start, edit.range.end);
            assert!(key(s) <= key(e), "rename: {edit:?}");
            if let Some(p) = previous {
                assert!(key(p) <= key(s), "rename: {edit:?} out of order or overlapping");
            }
            previous = Some(e);
            let a = self.index.offset(ours(s), self.encoding);
            let b = self.index.offset(ours(e), self.encoding);
            let replaced = cas_lang::name(&self.text[a..b]);
            assert_eq!(replaced, old.as_str(), "rename: {edit:?} is not over `{old}`");
        }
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

/// A finite interval from the bytes: ordered seven times in eight, else as
/// drawn (maybe empty or reversed).
fn interval(u: &mut Unstructured) -> Result<[f64; 2]> {
    let mut finite = || -> Result<f64> {
        let v: f64 = u.arbitrary()?;
        Ok(if v.is_finite() { v } else { 0.0 })
    };
    let (a, b) = (finite()?, finite()?);
    Ok(if u.ratio(7u8, 8u8)? && b < a { [b, a] } else { [a, b] })
}

/// The integer ids of a run result's graphics, in order.
fn graphics_ids(result: &Value) -> Vec<i64> {
    let statements = result["statements"].as_array().into_iter().flatten();
    let graphics = statements.filter_map(|s| s["result"]["graphics"].as_array()).flatten();
    graphics.filter_map(|g| g["id"].as_i64()).collect()
}

/// A notification message.
fn note(method: &str, params: Value) -> Message {
    Message::Notification(Notification::new(method.to_owned(), params))
}

/// The script after the text, ended by `Session::finish` however its steps
/// end; `Err` only when the bytes run out.
fn script(u: &mut Unstructured, text: String, fixes: &mut usize) -> Result<()> {
    let mut session = Session::start(u.arbitrary()?, text);
    let steps = steps(&mut session, u, fixes);
    session.finish();
    steps
}

/// The script's steps; `Err` only when the bytes run out.
fn steps(session: &mut Session, u: &mut Unstructured, fixes: &mut usize) -> Result<()> {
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
            Step::Request { method: Method::DocumentSymbol, .. } => session.document_symbol(),
            Step::Request { method: Method::Definition, pos, .. } => session.definition(pos),
            Step::Request { method: Method::References, pos, .. } => session.references(pos),
            Step::Request { method: Method::PrepareRename, pos, .. } => {
                session.prepare_rename(pos);
            }
            Step::Request { method: Method::Rename, pos, new_name, .. } => {
                session.rename(pos, &new_name);
            }
            Step::Request { method: Method::Run, .. } => session.run(None, false),
            Step::Request { method: Method::RunRange, pos, end, .. } => {
                session.run(Some((pos, end)), false);
            }
            Step::Request { method: Method::ExecuteRun, pos, end, ranged, .. } => {
                session.run(ranged.then_some((pos, end)), true);
            }
            Step::Request { method: Method::Symbols, .. } => session.symbols(),
            Step::Request { method: Method::Reset, .. } => session.reset(),
            Step::Request { method: Method::InlayHint, pos, end, .. } => {
                session.inlay_hint(pos, end);
            }
            Step::Interrupt => session.interrupt(),
            Step::Cancel { which } => session.cancel(which),
            Step::Settle => session.settle(),
            Step::Plot { version, ids, x, y, z } => session.plot(version, ids, x, y, z),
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
                    Method::Definition => session.definition(p),
                    Method::References => session.references(p),
                    Method::PrepareRename => session.prepare_rename(p),
                    Method::Rename => session.rename(p, RENAMED),
                    Method::SemanticTokensFull
                    | Method::DocumentSymbol
                    | Method::Run
                    | Method::RunRange
                    | Method::ExecuteRun
                    | Method::Symbols
                    | Method::Reset
                    | Method::InlayHint => {
                        unreachable!("not a range-taking request")
                    }
                }
            }
            let edit = session.whole();
            session.apply_fixes(edit, &mut fixes);
            session.semantic_full();
            session.document_symbol();
            // The sweep runs no code: its run took INITED to 363 s
            // (CAS-DOC-61 §22's lever, T7); scripts keep theirs.
            if utf8_offered {
                let end = session.end();
                session.inlay_hint(Position { line: 0, character: 0 }, end);
                session.symbols();
            }
            session.finish();
        }
    } else {
        let _ = script(&mut Unstructured::new(script_bytes), text, &mut fixes);
    }
});
