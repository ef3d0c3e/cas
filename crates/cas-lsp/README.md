# cas-lsp

The language server of the surface language: a thin translator from cas-lang's parse, lowering
and line index to LSP 3.17. Nothing is evaluated. The design is in Lific page `CAS-DOC-61`.

## Layout

| File | Contents |
|---|---|
| `src/lib.rs` | `Server` (re-exported) and `run_stdio`: `Connection::stdio()` from lsp-server, each message through `Server::handle`, every output sent, until `exit_code()` is `Some`; a closed stdin without `exit` gives 1. |
| `src/server.rs` | `Server`, the core with no I/O: `new`, `handle` (one message in, the response then any `publishDiagnostics` out), `exit_code`. The lifecycle (`ServerNotInitialized` before `initialize`, `InvalidRequest` for a second one and after `shutdown`), dispatch by method (`MethodNotFound`, `InvalidParams` with serde's message), `$/cancelRequest` and unknown notifications ignored. `initialize` picks `utf-8` when the client offers it in `general.positionEncodings`, else `utf-16`, and gives the capabilities: `positionEncoding`, `textDocumentSync` (open and close, full), `codeActionProvider` (`quickfix`), `semanticTokensProvider` (the legend, `full` and `range`). |
| `src/documents.rs` | The open documents by URI text: text, version, `LineIndex` and `Parse`, rebuilt on each change. `didChange` applies its changes in order (a ranged one as an edit through the index). |
| `src/convert.rs` | Byte ranges to and from LSP positions through `LineIndex`, in the negotiated encoding. |
| `src/diagnostics.rs` | The parse errors, then lowering's diagnostics, merged by start: severity Error (1), lowering's notes Information (3), source `cas`, code the kind's variant name, message the `Display` text. Published after `didOpen` and each `didChange` with the version, as an empty list without one after `didClose`. |
| `src/code_action.rs` | `textDocument/codeAction`: a `quickfix` (`isPreferred`) for each fix of the problems that overlap or touch the range, recomputed from the current text, identical fixes as one action, titled "Insert", "Remove", "Replace … with …" or "Start a new line". |
| `src/semantic_tokens.rs` | `textDocument/semanticTokens/full` and `/range` (CAS-DOC-61 §5): the legend (types keyword, number, string, comment, operator, function, variable, parameter, type; modifiers declaration, readonly, defaultLibrary); the parse's tokens in text order, a name classed by its symbol's `SymbolKind` (`declaration` at a definition) and any other token by its `SyntaxKind` group, punctuation, whitespace, line breaks, `Error` and names in error nodes left out; multi-line strings and block comments split per line, empty segments dropped; lengths in the negotiated encoding, relative encoding, no `resultId`. A range answer is the full answer's tokens that overlap the range (an empty range: those it lies in). A document not open gives null. |
| `src/main.rs` | The `cas-lsp` binary: `run_stdio`. |

## Testing

Tests run on CI only. `tests/protocol.rs` drives a `Server` in process with golden requests and full
expected answers as `serde_json::json!` values, positions written by hand (helpers in
`tests/common/mod.rs`; each test reports all its mismatches at once): initialize and the encoding
choice, the lifecycle errors, diagnostics over non-ASCII text in both encodings, a CRLF document,
half-typed input, a fix applied through `didChange`, identical fixes, and `didClose`.
`tests/semantic_tokens.rs` decodes the answers' `data` into (line, start, length, type, modifiers)
written by hand: the advertised legend, every class and modifier with a definition and a use, a
nested block comment and a multi-line string (LF and CRLF), non-ASCII text in both encodings,
half-typed input, documents not open, and range requests. `tests/stdio.rs`
runs the built binary over stdio through initialize, didOpen, codeAction, shutdown and exit, and
checks exit status 0; every wait is bounded at 20 s, so a stuck server fails the test instead of
hanging the job. Locally: `cargo build -p cas-lsp --all-targets`, clippy and fmt.

## Editors

The editor setup comes with the TextMate grammar and the VS Code client (2.3 T9).
