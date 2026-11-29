//! The server's core (CAS-DOC-61 §2, §3): the lifecycle, dispatch by method,
//! the capabilities and the position encoding.

use cas_lang::analysis::lines::Encoding;
use lsp_server::{ErrorCode, ExtractError, Message, Notification, Request, RequestId, Response};
use lsp_types::{
    CodeActionKind, CodeActionOptions, CodeActionParams, CodeActionProviderCapability,
    CompletionItem, CompletionOptions, CompletionParams, CompletionResponse,
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    DocumentSymbolParams, DocumentSymbolResponse, GotoDefinitionParams, HoverParams,
    HoverProviderCapability, InitializeParams, InitializeResult, OneOf, PositionEncodingKind,
    PublishDiagnosticsParams, ReferenceParams, RenameOptions, RenameParams,
    SemanticTokensFullOptions, SemanticTokensOptions, SemanticTokensParams,
    SemanticTokensRangeParams, SemanticTokensServerCapabilities, ServerCapabilities, ServerInfo,
    SignatureHelpOptions, SignatureHelpParams, TextDocumentPositionParams,
    TextDocumentSyncCapability, TextDocumentSyncKind, TextDocumentSyncOptions,
    WorkDoneProgressOptions,
};
use serde_json::Value;

use crate::code_action::code_actions;
use crate::completion;
use crate::diagnostics::publish;
use crate::documents::{Document, Documents};
use crate::hover::hover;
use crate::navigation;
use crate::outline::document_symbols;
use crate::semantic_tokens;
use crate::signature_help::signature_help;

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
}

impl Default for Server {
    fn default() -> Server {
        Server {
            state: State::Uninitialized,
            encoding: Encoding::Utf16,
            documents: Documents::default(),
            exit: None,
        }
    }
}

impl Server {
    /// A server waiting for `initialize`.
    #[must_use]
    pub fn new() -> Server {
        Server::default()
    }

    /// One incoming message to the outgoing messages it causes, in order:
    /// the response to a request (exactly one, same id), then any
    /// `textDocument/publishDiagnostics` notifications.
    pub fn handle(&mut self, message: Message) -> Vec<Message> {
        if self.exit.is_some() {
            return Vec::new();
        }
        match message {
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
            // The server sends the client no requests in 2.3.
            Message::Response(_) => Vec::new(),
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
                self.state = State::ShutDown;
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
            _ => error(
                id,
                ErrorCode::MethodNotFound,
                &format!("unknown method {method}"),
            ),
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
                Some(PublishDiagnosticsParams {
                    uri,
                    diagnostics: Vec::new(),
                    version: None,
                })
            }
            // `initialized`, `$/cancelRequest` (each request is answered
            // before the next message is read) and the rest are ignored.
            _ => None,
        }
    }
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
