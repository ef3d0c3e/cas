//! The server's core (CAS-DOC-61 §2, §3): the lifecycle, dispatch by method,
//! the capabilities and the position encoding; running documents (§16-§18):
//! the pending jobs, their documents' workers, and the answers of runs; the
//! last report of each document (§17 `cas/symbols`, §19 inlay hints and
//! their refresh) and `workspace/executeCommand`.

use std::collections::{HashMap, HashSet, VecDeque};

use cas_lang::Interrupt;
use cas_lang::analysis::lines::Encoding;
use crossbeam_channel::{Receiver, Sender};
use lsp_server::{
    ErrorCode, ExtractError, Message, Notification, Request, RequestId, Response, ResponseError,
};
use lsp_types::request::InlayHintRefreshRequest;
use lsp_types::{
    CancelParams, CodeActionKind, CodeActionOptions, CodeActionParams,
    CodeActionProviderCapability, CompletionItem, CompletionOptions, CompletionParams,
    CompletionResponse, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, DocumentSymbolParams, DocumentSymbolResponse, ExecuteCommandOptions,
    ExecuteCommandParams, GotoDefinitionParams, HoverParams, HoverProviderCapability,
    InitializeParams, InitializeResult, InlayHint, InlayHintParams, NumberOrString, OneOf,
    PositionEncodingKind, PublishDiagnosticsParams, ReferenceParams, RenameOptions, RenameParams,
    SemanticTokensFullOptions, SemanticTokensOptions, SemanticTokensParams,
    SemanticTokensRangeParams, SemanticTokensServerCapabilities, ServerCapabilities, ServerInfo,
    SignatureHelpOptions, SignatureHelpParams, TextDocumentPositionParams,
    TextDocumentSyncCapability, TextDocumentSyncKind, TextDocumentSyncOptions, Uri,
    WorkDoneProgressOptions,
};
use serde_json::{Value, json};

use crate::code_action::code_actions;
use crate::completion;
use crate::convert;
use crate::definitions::{self, Symbol};
use crate::diagnostics::publish;
use crate::documents::{Document, Documents};
use crate::graphics;
use crate::hover::hover;
use crate::inlay_hints;
use crate::navigation;
use crate::outline::document_symbols;
use crate::run;
use crate::semantic_tokens;
use crate::signature_help::signature_help;
use crate::worker::{self, Job, Live, Outcome, Report, Runs, What};

/// Where the server is in the protocol's lifecycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    /// Before `initialize`.
    #[default]
    Uninitialized,
    /// Between `initialize` and `shutdown`.
    Running,
    /// After `shutdown`: only `exit` counts.
    ShutDown,
}

/// The language server with no I/O: one message in, the messages it causes
/// out (CAS-DOC-61 §2).
#[derive(Debug)]
pub struct Server {
    state: State,
    encoding: Encoding,
    documents: Documents,
    exit: Option<i32>,
    runs: Runs,
    /// The jobs that have not reported yet, by request.
    pending: HashMap<RequestId, Pending>,
    /// The workers of the documents that ran, by URI.
    workers: HashMap<String, Worker>,
    /// Inline: the jobs not run yet, in request order.
    queue: VecDeque<Job>,
    /// The workers' reports; the server keeps a sender, so it stays connected.
    reports: (Sender<Report>, Receiver<Report>),
    /// The last run's report of each open document, by URI (§17, §19).
    last: HashMap<String, Snapshot>,
    /// The client takes `workspace/inlayHint/refresh` (§19).
    refresh: bool,
    /// The refreshes sent so far, for their ids `cas-refresh-<n>`.
    refreshes: u64,
    /// The refreshes the client has not answered yet.
    unanswered: HashSet<RequestId>,
}

/// What a document's last run left: what `cas/symbols` and
/// `textDocument/inlayHint` answer from.
#[derive(Debug)]
struct Snapshot {
    /// The version that ran.
    version: i32,
    hints: Vec<InlayHint>,
    definitions: Vec<Symbol>,
}

/// A job that has not reported yet.
#[derive(Debug)]
struct Pending {
    uri: String,
    interrupt: Interrupt,
    /// `$/cancelRequest` came for it.
    cancelled: bool,
    /// A `cas/reset`, which no cancel withdraws.
    reset: bool,
    /// A `cas/plot` (CAS-DOC-63 §7).
    plot: bool,
}

/// A document's worker.
#[derive(Debug)]
enum Worker {
    /// A `cas-run` thread, ending when this sender is dropped.
    Thread(Sender<Job>),
    /// Inline: the session, made by the first `settle` that runs a job of it.
    Inline(Option<Box<Live>>),
}

impl Default for Server {
    fn default() -> Server {
        Server::with_runs(Runs::default())
    }
}

impl Server {
    /// A server waiting for `initialize`, a worker thread per document.
    #[must_use]
    pub fn new() -> Server {
        Server::default()
    }

    /// A server waiting for `initialize` that runs documents as `runs` says.
    #[must_use]
    pub fn with_runs(runs: Runs) -> Server {
        Server {
            state: State::Uninitialized,
            encoding: Encoding::Utf16,
            documents: Documents::default(),
            exit: None,
            runs,
            pending: HashMap::new(),
            workers: HashMap::new(),
            queue: VecDeque::new(),
            reports: crossbeam_channel::unbounded(),
            last: HashMap::new(),
            refresh: false,
            refreshes: 0,
            unanswered: HashSet::new(),
        }
    }

    /// The channel the workers report on. Inline nothing is ever sent on it.
    #[must_use]
    pub fn reports(&self) -> Receiver<Report> {
        self.reports.1.clone()
    }

    /// A report to the response to its request (none after `exit`), then
    /// `workspace/inlayHint/refresh` when the client takes it (§19).
    pub fn finished(&mut self, report: Report) -> Vec<Message> {
        let Some(pending) = self.pending.remove(&report.id) else {
            return Vec::new();
        };
        if self.exit.is_some() {
            return Vec::new();
        }
        let id = report.id;
        let response = match report.outcome {
            Outcome::Ran {
                result,
                stopped,
                version,
                hints,
                definitions,
            } => {
                // A document closed meanwhile has no worker, and keeps nothing.
                if self.workers.contains_key(&report.uri) {
                    self.last.insert(
                        report.uri,
                        Snapshot {
                            version,
                            hints,
                            definitions,
                        },
                    );
                }
                if pending.cancelled && stopped {
                    Response {
                        id,
                        response_result: Err(ResponseError {
                            code: ErrorCode::RequestCanceled as i32,
                            message: "the run was cancelled".to_owned(),
                            data: Some(result),
                        }),
                    }
                } else {
                    Response::new_ok(id, result)
                }
            }
            Outcome::Reset => {
                self.last.remove(&report.uri);
                Response::new_ok(id, Value::Null)
            }
            // A plot changes nothing a run left: no refresh after it.
            Outcome::Plotted(result) => {
                return vec![Message::Response(Response::new_ok(id, result))];
            }
            Outcome::Stale => return vec![Message::Response(stale(id))],
            Outcome::PlotStopped => {
                return vec![Message::Response(error(
                    id,
                    ErrorCode::RequestCanceled,
                    "the plot was cancelled",
                ))];
            }
            // The session is a fresh one: what the last run left is gone.
            Outcome::Panicked(panic) => {
                self.last.remove(&report.uri);
                let failure = if pending.plot {
                    worker::plot_failure(&panic)
                } else {
                    worker::failure(&panic)
                };
                error(id, ErrorCode::InternalError, &failure)
            }
        };
        let mut out = vec![Message::Response(response)];
        if self.refresh {
            self.refreshes += 1;
            let id = RequestId::from(format!("cas-refresh-{}", self.refreshes));
            self.unanswered.insert(id.clone());
            out.push(Message::Request(Request::new(
                id,
                <InlayHintRefreshRequest as lsp_types::request::Request>::METHOD.to_owned(),
                Value::Null,
            )));
        }
        out
    }

    /// Inline: runs every queued job in request order on this thread and
    /// returns what `finished` gives for each. With threads: nothing.
    pub fn settle(&mut self) -> Vec<Message> {
        let mut out = Vec::new();
        while let Some(job) = self.queue.pop_front() {
            let runs = self.runs.clone();
            let report = match self.workers.get_mut(job.uri.as_str()) {
                Some(Worker::Inline(session)) => {
                    let session =
                        session.get_or_insert_with(|| Box::new(worker::session(runs.limits)));
                    worker::step(session, &job, &runs, &worker::run_job)
                }
                // Closed meanwhile: its jobs were interrupted, and run on a
                // session of their own.
                _ => worker::step(
                    &mut worker::session(runs.limits),
                    &job,
                    &runs,
                    &worker::run_job,
                ),
            };
            out.extend(self.finished(report));
        }
        out
    }

    /// One incoming message to the outgoing messages it causes, in order:
    /// the response to a request (exactly one, same id, except for a run or
    /// a reset, answered by `finished` or `settle`), then any
    /// `textDocument/publishDiagnostics` notifications.
    pub fn handle(&mut self, message: Message) -> Vec<Message> {
        if self.exit.is_some() {
            return Vec::new();
        }
        match message {
            Message::Request(request)
                if self.state == State::Running
                    && matches!(
                        request.method.as_str(),
                        "cas/run" | "cas/reset" | "cas/plot" | "workspace/executeCommand"
                    ) =>
            {
                let answer = if request.method == "workspace/executeCommand" {
                    match command(request) {
                        Ok(run) => self.job(run),
                        Err(refused) => Some(refused),
                    }
                } else {
                    self.job(request)
                };
                answer.map(Message::Response).into_iter().collect()
            }
            Message::Request(request) => vec![Message::Response(self.request(request))],
            Message::Notification(notification) => self
                .notification(notification)
                .into_iter()
                .map(|params| {
                    Message::Notification(Notification::new(
                        "textDocument/publishDiagnostics".to_owned(),
                        params,
                    ))
                })
                .collect(),
            // A refresh's answer is consumed; any other response is ignored.
            Message::Response(response) => {
                self.unanswered.remove(&response.id);
                Vec::new()
            }
        }
    }

    /// `Some(0)` once `exit` arrives after `shutdown`, `Some(1)` when it
    /// arrives without one; `None` before.
    #[must_use]
    pub fn exit_code(&self) -> Option<i32> {
        self.exit
    }

    fn request(&mut self, request: Request) -> Response {
        let id = request.id.clone();
        let method = request.method.clone();
        match self.state {
            State::Uninitialized if method != "initialize" => {
                return error(
                    id,
                    ErrorCode::ServerNotInitialized,
                    "the server is not initialized",
                );
            }
            State::Running if method == "initialize" => {
                return error(
                    id,
                    ErrorCode::InvalidRequest,
                    "the server is already initialized",
                );
            }
            State::ShutDown => {
                return error(id, ErrorCode::InvalidRequest, "the server is shut down");
            }
            _ => {}
        }
        match method.as_str() {
            "initialize" => match request.extract::<InitializeParams>(&method) {
                Ok((id, params)) => {
                    self.state = State::Running;
                    Response::new_ok(id, self.initialize(&params))
                }
                Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
            },
            "shutdown" => {
                self.shut_down();
                Response::new_ok(id, Value::Null)
            }
            "textDocument/codeAction" => match request.extract::<CodeActionParams>(&method) {
                Ok((id, params)) => match self.documents.get(&params.text_document.uri) {
                    Some(document) => {
                        Response::new_ok(id, code_actions(document, &params, self.encoding))
                    }
                    None => Response::new_ok(id, Value::Null),
                },
                Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
            },
            "textDocument/semanticTokens/full" => {
                match request.extract::<SemanticTokensParams>(&method) {
                    Ok((id, params)) => match self.documents.get(&params.text_document.uri) {
                        Some(document) => {
                            Response::new_ok(id, semantic_tokens::full(document, self.encoding))
                        }
                        None => Response::new_ok(id, Value::Null),
                    },
                    Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
                }
            }
            "textDocument/semanticTokens/range" => {
                match request.extract::<SemanticTokensRangeParams>(&method) {
                    Ok((id, params)) => match self.documents.get(&params.text_document.uri) {
                        Some(document) => Response::new_ok(
                            id,
                            semantic_tokens::range(document, params.range, self.encoding),
                        ),
                        None => Response::new_ok(id, Value::Null),
                    },
                    Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
                }
            }
            "textDocument/completion" => self.completion(id, request),
            "completionItem/resolve" => match request.extract::<CompletionItem>(&method) {
                Ok((id, item)) => Response::new_ok(id, completion::resolve(item)),
                Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
            },
            "textDocument/signatureHelp" => self.signature_help(id, request),
            "textDocument/hover" => self.hover(id, request),
            "textDocument/documentSymbol" => {
                match request.extract::<DocumentSymbolParams>(&method) {
                    Ok((id, params)) => match self.documents.get(&params.text_document.uri) {
                        Some(document) => Response::new_ok(
                            id,
                            DocumentSymbolResponse::Nested(document_symbols(
                                document,
                                self.encoding,
                            )),
                        ),
                        None => Response::new_ok(id, Value::Null),
                    },
                    Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
                }
            }
            "textDocument/definition" => self.definition(id, request),
            "textDocument/references" => self.references(id, request),
            "textDocument/prepareRename" => self.prepare_rename(id, request),
            "textDocument/rename" => self.rename(id, request),
            "cas/symbols" => self.symbols(id, request.params),
            "textDocument/inlayHint" => self.inlay_hints(id, request),
            _ => error(
                id,
                ErrorCode::MethodNotFound,
                &format!("unknown method {method}"),
            ),
        }
    }

    /// `cas/run`, `cas/reset` (CAS-DOC-61 §17) and `cas/plot` (CAS-DOC-63
    /// §7): an error, a reset with nothing to reset or a plot with no run
    /// is answered now, anything else becomes a job.
    fn job(&mut self, request: Request) -> Option<Response> {
        let id = request.id;
        let reset = request.method == "cas/reset";
        let plot = request.method == "cas/plot";
        if plot {
            let params = match graphics::params(request.params) {
                Ok(params) => params,
                Err(e) => return Some(error(id, ErrorCode::InvalidParams, &e)),
            };
            // No worker: the document never ran, or was closed.
            if !self.workers.contains_key(params.uri.as_str()) {
                return Some(stale(id));
            }
            let what = What::Plot {
                version: params.version,
                ids: params.ids,
                x: params.x,
                y: params.y,
                z: params.z,
            };
            return self.send(id, params.uri, what, false, true);
        }
        let params = match run::params(request.params) {
            Ok(params) => params,
            Err(e) => return Some(error(id, ErrorCode::InvalidParams, &e)),
        };
        let key = params.uri.as_str().to_owned();
        let what = if reset {
            if self.documents.get(&params.uri).is_none() || !self.workers.contains_key(&key) {
                return Some(Response::new_ok(id, Value::Null));
            }
            self.interrupt(&key);
            What::Reset
        } else {
            let Some(document) = self.documents.get(&params.uri) else {
                return Some(error(
                    id,
                    ErrorCode::RequestFailed,
                    "the document is not open",
                ));
            };
            let range = match params.range {
                None => 0..document.text.len(),
                Some(range) => {
                    let start = convert::offset(&document.index, range.start, self.encoding);
                    let end = convert::offset(&document.index, range.end, self.encoding);
                    start..end.max(start)
                }
            };
            What::Run {
                text: document.text.clone(),
                range,
                version: document.version,
                encoding: self.encoding,
            }
        };
        self.send(id, params.uri, what, reset, false)
    }

    /// Queues the job `what` of `uri` on its worker, made when there is
    /// none; an answer when no worker takes it.
    fn send(
        &mut self,
        id: RequestId,
        uri: Uri,
        what: What,
        reset: bool,
        plot: bool,
    ) -> Option<Response> {
        let key = uri.as_str().to_owned();
        let job = Job {
            id: id.clone(),
            uri,
            what,
            interrupt: Interrupt::new(),
        };
        if !self.workers.contains_key(&key) {
            let worker = if self.runs.inline {
                Worker::Inline(None)
            } else {
                match worker::spawn(self.runs.clone(), self.reports.0.clone()) {
                    Ok(jobs) => Worker::Thread(jobs),
                    Err(e) => {
                        return Some(error(
                            id,
                            ErrorCode::InternalError,
                            &format!("the run failed: no worker thread: {e}"),
                        ));
                    }
                }
            };
            self.workers.insert(key.clone(), worker);
        }
        self.pending.insert(
            id.clone(),
            Pending {
                uri: key.clone(),
                interrupt: job.interrupt.clone(),
                cancelled: false,
                reset,
                plot,
            },
        );
        match self.workers.get(&key) {
            Some(Worker::Thread(jobs)) => {
                if jobs.send(job).is_err() {
                    // The worker is gone: its loop ended with a send error.
                    self.pending.remove(&id);
                    self.workers.remove(&key);
                    return Some(error(
                        id,
                        ErrorCode::InternalError,
                        "the run failed: the document's worker ended",
                    ));
                }
            }
            _ => self.queue.push_back(job),
        }
        None
    }

    /// `shutdown`: every job stops, and the stopped runs answer later (§16).
    fn shut_down(&mut self) {
        for pending in self.pending.values() {
            pending.interrupt.interrupt();
        }
        self.state = State::ShutDown;
    }

    /// Sets the interrupt of every pending job of the document `key` (§18).
    fn interrupt(&self, key: &str) {
        for pending in self.pending.values().filter(|p| p.uri == key) {
            pending.interrupt.interrupt();
        }
    }

    /// `cas/symbols` (CAS-DOC-61 §17) from the last report; null for a
    /// document not open.
    fn symbols(&self, id: RequestId, params: Value) -> Response {
        let uri = match run::params(params) {
            Ok(params) => params.uri,
            Err(e) => return error(id, ErrorCode::InvalidParams, &e),
        };
        let Some(document) = self.documents.get(&uri) else {
            return Response::new_ok(id, Value::Null);
        };
        let answer = match self.last.get(uri.as_str()) {
            Some(last) => definitions::answer(
                Some(last.version),
                &last.definitions,
                last.version == document.version,
            ),
            None => definitions::answer(None, &[], true),
        };
        Response::new_ok(id, answer)
    }

    /// `textDocument/inlayHint` (CAS-DOC-61 §19) from the last report: none
    /// once the document's version is not the report's; null for a
    /// document not open.
    fn inlay_hints(&self, id: RequestId, request: Request) -> Response {
        match request.extract::<InlayHintParams>("textDocument/inlayHint") {
            Ok((id, params)) => {
                let uri = &params.text_document.uri;
                let Some(document) = self.documents.get(uri) else {
                    return Response::new_ok(id, Value::Null);
                };
                let hints: Vec<InlayHint> = match self.last.get(uri.as_str()) {
                    Some(last) if last.version == document.version => {
                        inlay_hints::in_range(&last.hints, params.range)
                    }
                    _ => Vec::new(),
                };
                Response::new_ok(id, hints)
            }
            Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
        }
    }

    /// `textDocument/completion` (CAS-DOC-61 §6); null for a document not open.
    fn completion(&self, id: RequestId, request: Request) -> Response {
        match request.extract::<CompletionParams>("textDocument/completion") {
            Ok((id, params)) => {
                let at = params.text_document_position;
                match self.documents.get(&at.text_document.uri) {
                    Some(document) => Response::new_ok(
                        id,
                        CompletionResponse::List(completion::completion(
                            document,
                            at.position,
                            self.encoding,
                        )),
                    ),
                    None => Response::new_ok(id, Value::Null),
                }
            }
            Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
        }
    }

    /// `textDocument/signatureHelp` (CAS-DOC-61 §7); null for a document not
    /// open.
    fn signature_help(&self, id: RequestId, request: Request) -> Response {
        match request.extract::<SignatureHelpParams>("textDocument/signatureHelp") {
            Ok((id, params)) => {
                let at = params.text_document_position_params;
                match self.documents.get(&at.text_document.uri) {
                    Some(document) => {
                        Response::new_ok(id, signature_help(document, at.position, self.encoding))
                    }
                    None => Response::new_ok(id, Value::Null),
                }
            }
            Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
        }
    }

    /// `textDocument/hover` (CAS-DOC-61 §8); null for a document not open.
    fn hover(&self, id: RequestId, request: Request) -> Response {
        match request.extract::<HoverParams>("textDocument/hover") {
            Ok((id, params)) => {
                let at = params.text_document_position_params;
                match self.documents.get(&at.text_document.uri) {
                    Some(document) => {
                        Response::new_ok(id, hover(document, at.position, self.encoding))
                    }
                    None => Response::new_ok(id, Value::Null),
                }
            }
            Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
        }
    }

    /// `textDocument/definition` (CAS-DOC-61 §9); null for a document not
    /// open.
    fn definition(&self, id: RequestId, request: Request) -> Response {
        match request.extract::<GotoDefinitionParams>("textDocument/definition") {
            Ok((id, params)) => {
                let at = params.text_document_position_params;
                match self.documents.get(&at.text_document.uri) {
                    Some(document) => Response::new_ok(
                        id,
                        navigation::definition(document, at.position, self.encoding),
                    ),
                    None => Response::new_ok(id, Value::Null),
                }
            }
            Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
        }
    }

    /// `textDocument/references` (CAS-DOC-61 §9); null for a document not
    /// open.
    fn references(&self, id: RequestId, request: Request) -> Response {
        match request.extract::<ReferenceParams>("textDocument/references") {
            Ok((id, params)) => {
                let at = params.text_document_position;
                match self.documents.get(&at.text_document.uri) {
                    Some(document) => Response::new_ok(
                        id,
                        navigation::references(
                            document,
                            at.position,
                            params.context.include_declaration,
                            self.encoding,
                        ),
                    ),
                    None => Response::new_ok(id, Value::Null),
                }
            }
            Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
        }
    }

    /// `textDocument/prepareRename` (CAS-DOC-61 §9); null for a document not
    /// open.
    fn prepare_rename(&self, id: RequestId, request: Request) -> Response {
        match request.extract::<TextDocumentPositionParams>("textDocument/prepareRename") {
            Ok((id, at)) => match self.documents.get(&at.text_document.uri) {
                Some(document) => Response::new_ok(
                    id,
                    navigation::prepare_rename(document, at.position, self.encoding),
                ),
                None => Response::new_ok(id, Value::Null),
            },
            Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
        }
    }

    /// `textDocument/rename` (CAS-DOC-61 §9): a refusal is `RequestFailed`;
    /// null for a document not open.
    fn rename(&self, id: RequestId, request: Request) -> Response {
        match request.extract::<RenameParams>("textDocument/rename") {
            Ok((id, params)) => {
                let at = params.text_document_position;
                match self.documents.get(&at.text_document.uri) {
                    Some(document) => match navigation::rename(
                        document,
                        at.position,
                        &params.new_name,
                        self.encoding,
                    ) {
                        Ok(edit) => Response::new_ok(id, edit),
                        Err(refusal) => error(id, ErrorCode::RequestFailed, &refusal),
                    },
                    None => Response::new_ok(id, Value::Null),
                }
            }
            Err(e) => error(id, ErrorCode::InvalidParams, &message(&e)),
        }
    }

    /// Picks the position encoding and gives the capabilities (CAS-DOC-61 §3).
    fn initialize(&mut self, params: &InitializeParams) -> InitializeResult {
        let utf8 = params
            .capabilities
            .general
            .as_ref()
            .and_then(|general| general.position_encodings.as_ref())
            .is_some_and(|offered| offered.contains(&PositionEncodingKind::UTF8));
        self.encoding = if utf8 {
            Encoding::Utf8
        } else {
            Encoding::Utf16
        };
        self.refresh = params
            .capabilities
            .workspace
            .as_ref()
            .and_then(|workspace| workspace.inlay_hint.as_ref())
            .and_then(|inlay_hint| inlay_hint.refresh_support)
            .unwrap_or(false);
        InitializeResult {
            capabilities: ServerCapabilities {
                position_encoding: Some(if utf8 {
                    PositionEncodingKind::UTF8
                } else {
                    PositionEncodingKind::UTF16
                }),
                text_document_sync: Some(TextDocumentSyncCapability::Options(
                    TextDocumentSyncOptions {
                        open_close: Some(true),
                        change: Some(TextDocumentSyncKind::FULL),
                        ..TextDocumentSyncOptions::default()
                    },
                )),
                code_action_provider: Some(CodeActionProviderCapability::Options(
                    CodeActionOptions {
                        code_action_kinds: Some(vec![CodeActionKind::QUICKFIX]),
                        ..CodeActionOptions::default()
                    },
                )),
                semantic_tokens_provider: Some(
                    SemanticTokensServerCapabilities::SemanticTokensOptions(
                        SemanticTokensOptions {
                            legend: semantic_tokens::legend(),
                            full: Some(SemanticTokensFullOptions::Bool(true)),
                            range: Some(true),
                            ..SemanticTokensOptions::default()
                        },
                    ),
                ),
                completion_provider: Some(CompletionOptions {
                    trigger_characters: Some(vec![":".to_owned()]),
                    resolve_provider: Some(true),
                    ..CompletionOptions::default()
                }),
                signature_help_provider: Some(SignatureHelpOptions {
                    trigger_characters: Some(vec!["(".to_owned(), ",".to_owned()]),
                    ..SignatureHelpOptions::default()
                }),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                document_symbol_provider: Some(OneOf::Left(true)),
                definition_provider: Some(OneOf::Left(true)),
                references_provider: Some(OneOf::Left(true)),
                rename_provider: Some(OneOf::Right(RenameOptions {
                    prepare_provider: Some(true),
                    work_done_progress_options: WorkDoneProgressOptions::default(),
                })),
                execute_command_provider: Some(ExecuteCommandOptions {
                    commands: vec!["cas.run".to_owned()],
                    work_done_progress_options: WorkDoneProgressOptions::default(),
                }),
                inlay_hint_provider: Some(OneOf::Left(true)),
                experimental: Some(json!({ "cas": { "version": 1 } })),
                ..ServerCapabilities::default()
            },
            server_info: Some(ServerInfo {
                name: "cas-lsp".to_owned(),
                version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            }),
        }
    }

    /// Handles a notification; gives the diagnostics to publish, if any.
    fn notification(&mut self, notification: Notification) -> Option<PublishDiagnosticsParams> {
        let method = notification.method.clone();
        if method == "exit" {
            // 0 after `shutdown`, 1 without it.
            self.exit = Some(i32::from(self.state != State::ShutDown));
            return None;
        }
        if self.state != State::Running {
            return None;
        }
        match method.as_str() {
            "textDocument/didOpen" => {
                let params: DidOpenTextDocumentParams = notification.extract(&method).ok()?;
                let item = params.text_document;
                let uri = item.uri.clone();
                self.documents
                    .open(Document::new(item.uri, item.version, item.text));
                Some(publish(self.documents.get(&uri)?, self.encoding))
            }
            "textDocument/didChange" => {
                let params: DidChangeTextDocumentParams = notification.extract(&method).ok()?;
                let id = params.text_document;
                let document = self.documents.get_mut(&id.uri)?;
                document.change(id.version, params.content_changes, self.encoding);
                Some(publish(document, self.encoding))
            }
            "textDocument/didClose" => {
                let params: DidCloseTextDocumentParams = notification.extract(&method).ok()?;
                let uri = params.text_document.uri;
                self.documents.close(&uri);
                self.last.remove(uri.as_str());
                // Its jobs stop and still answer; its worker ends after them.
                self.interrupt(uri.as_str());
                self.workers.remove(uri.as_str());
                Some(PublishDiagnosticsParams {
                    uri,
                    diagnostics: Vec::new(),
                    version: None,
                })
            }
            "$/cancelRequest" => {
                let params: CancelParams = notification.extract(&method).ok()?;
                let id = match params.id {
                    NumberOrString::Number(n) => RequestId::from(n),
                    NumberOrString::String(s) => RequestId::from(s),
                };
                // Only a pending run or plot: every other request was answered in
                // `handle`, and a reset is not withdrawn (§18).
                let pending = self.pending.get_mut(&id).filter(|p| !p.reset)?;
                pending.cancelled = true;
                pending.interrupt.interrupt();
                None
            }
            "cas/interrupt" => {
                let params = run::params(notification.params).ok()?;
                self.interrupt(params.uri.as_str());
                None
            }
            // `initialized` and the rest are ignored.
            _ => None,
        }
    }
}

/// `workspace/executeCommand` `cas.run` with `[uri]` or `[uri, range]` as the
/// `cas/run` request it stands for (§19), or its refusal.
fn command(request: Request) -> Result<Request, Response> {
    let id = request.id.clone();
    let (id, params) = request
        .extract::<ExecuteCommandParams>("workspace/executeCommand")
        .map_err(|e| error(id, ErrorCode::InvalidParams, &message(&e)))?;
    if params.command != "cas.run" {
        let refusal = format!("unknown command `{}`", params.command);
        return Err(error(id, ErrorCode::InvalidParams, &refusal));
    }
    let wrong = || {
        error(
            id.clone(),
            ErrorCode::InvalidParams,
            "cas.run takes a document's URI and, optionally, a range",
        )
    };
    let mut arguments = params.arguments.into_iter();
    let uri = match arguments.next() {
        Some(Value::String(uri)) if uri.parse::<Uri>().is_ok() => uri,
        _ => return Err(wrong()),
    };
    let range = match arguments.next() {
        None => None,
        Some(range) => {
            Some(serde_json::from_value::<lsp_types::Range>(range).map_err(|_| wrong())?)
        }
    };
    if arguments.next().is_some() {
        return Err(wrong());
    }
    Ok(Request::new(
        id,
        "cas/run".to_owned(),
        json!({ "textDocument": { "uri": uri }, "range": range }),
    ))
}

/// serde's message for parameters that do not fit.
fn message<T>(e: &ExtractError<T>) -> String {
    match e {
        ExtractError::JsonError { error, .. } => error.to_string(),
        // The method was matched before extracting.
        ExtractError::MethodMismatch(_) => "unexpected method".to_owned(),
    }
}

/// An error response.
fn error(id: RequestId, code: ErrorCode, message: &str) -> Response {
    Response::new_err(id, code as i32, message.to_owned())
}

/// A `cas/plot` of graphics the server does not keep (CAS-DOC-63 §7).
fn stale(id: RequestId) -> Response {
    error(
        id,
        ErrorCode::ContentModified,
        "the graphic is stale: run the document again",
    )
}
