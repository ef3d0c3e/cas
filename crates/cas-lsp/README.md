# cas-lsp

The language server of the surface language: a thin translator from cas-lang's parse, lowering
and line index to LSP 3.17. Queries evaluate nothing; a document runs only on request (`cas/run`),
in its own cas-lang session. The design is in Lific page `CAS-DOC-61`.

## Layout

| File | Contents |
|---|---|
| `src/lib.rs` | `Server`, `Runs` and `Report` (re-exported) and `run_stdio`: `Connection::stdio()` from lsp-server and a `crossbeam_channel::select!` loop over the client's messages (to `Server::handle`) and the workers' reports (to `Server::finished`), every output sent by this thread alone, until `exit_code()` is `Some`; a closed stdin without `exit` gives 1. After the loop it drops the server (and the job senders), then the connection, and joins the I/O threads; workers are never joined, so a worker still in its job cannot keep the process alive. |
| `src/server.rs` | `Server`, the core with no I/O: `new` (a worker thread per document), `with_runs` (`Runs { inline: true, .. }` queues jobs and runs them in `settle` on the caller's thread: the tests and the fuzz target), `handle` (one message in, the response then any `publishDiagnostics` out; every request but a run or a reset is answered here, also while a run is in progress), `reports`, `finished` (a report to its response, then `workspace/inlayHint/refresh` when the client offered `workspace.inlayHint.refreshSupport`: ids `cas-refresh-<n>`, after every run, cancelled or not, every reset and every panic; the client's answer is consumed by its id), `settle`, `exit_code`. The custom methods (CAS-DOC-61 §17-§18, version 1, advertised as `experimental.cas.version`): `cas/run` (the whole text or a range, a job on the document's session; RequestFailed -32803 for a document not open), `cas/reset` (interrupts the document's jobs, then a fresh session; null), `cas/interrupt` (sets the flag of each of the document's pending jobs), `$/cancelRequest` of a pending run (its flag set; RequestCanceled -32800 "the run was cancelled" with the stopped result as `data`), `cas/symbols` (answered at once from the document's last report), `cas/plot` (CAS-DOC-63 §7: `version`, `ids`, `window` `{x, y, z}` (`y`, `z` null or absent for none; `z` used for a 3D graphic only), a job like a run; InvalidParams -32602 for ids empty or over 64 or a window range empty or not finite; ContentModified -32801 "the graphic is stale: run the document again" with no worker, or for a version or an id the worker does not keep; RequestCanceled -32800 "the plot was cancelled" on a cancel, `cas/interrupt`, a reset or the watchdog; InternalError -32603 "the plot failed: …" on a panic; no inlay refresh after a plot). `workspace/executeCommand` `cas.run` with `[uri]` or `[uri, range]` is `cas/run` (InvalidParams "unknown command `…`" for another command, "cas.run takes a document's URI and, optionally, a range" for other arguments). Each document keeps its last run's report (version, hints, definitions), set by every run, cleared by a reset or a panic, dropped by `didClose`; `textDocument/inlayHint` answers from it. Each job has its own `Interrupt`, never cleared, so a stop is never lost; `didClose` and `shutdown` stop the jobs too (`shutdown` answers at once), and each stopped run answers with `"stopped": "interrupted"`. The lifecycle (`ServerNotInitialized` before `initialize`, `InvalidRequest` for a second one and after `shutdown`), dispatch by method (`MethodNotFound`, `InvalidParams` with serde's message), `$/cancelRequest` of anything but a pending run and unknown notifications ignored. `initialize` picks `utf-8` when the client offers it in `general.positionEncodings`, else `utf-16`, and gives the capabilities: `positionEncoding`, `textDocumentSync` (open and close, full), `codeActionProvider` (`quickfix`), `semanticTokensProvider` (the legend, `full` and `range`), `completionProvider` (trigger `:`, `resolveProvider`), `signatureHelpProvider` (triggers `(` and `,`), `hoverProvider`, `documentSymbolProvider`, `definitionProvider`, `referencesProvider`, `renameProvider` (`prepareProvider`), `executeCommandProvider` (`cas.run`), `inlayHintProvider`, `experimental` (`{ "cas": { "version": 1 } }`). A rename's refusal is `RequestFailed` (-32803) with §9's message. |
| `src/documents.rs` | The open documents by URI text: text, version, `LineIndex` and `Parse`, rebuilt on each change. `didChange` applies its changes in order (a ranged one as an edit through the index). |
| `src/convert.rs` | Byte ranges to and from LSP positions through `LineIndex`, in the negotiated encoding. |
| `src/diagnostics.rs` | The parse errors, then lowering's diagnostics, merged by start: severity Error (1), lowering's notes Information (3), source `cas`, code the kind's variant name, message the `Display` text. Published after `didOpen` and each `didChange` with the version, as an empty list without one after `didClose`. |
| `src/code_action.rs` | `textDocument/codeAction`: a `quickfix` (`isPreferred`) for each fix of the problems that overlap or touch the range, recomputed from the current text, identical fixes as one action, titled "Insert", "Remove", "Replace … with …" or "Start a new line". |
| `src/semantic_tokens.rs` | `textDocument/semanticTokens/full` and `/range` (CAS-DOC-61 §5): the legend (types keyword, number, string, comment, operator, function, variable, parameter, type; modifiers declaration, readonly, defaultLibrary); the parse's tokens in text order, a name classed by its symbol's `SymbolKind` (`declaration` at a definition) and any other token by its `SyntaxKind` group, punctuation, whitespace, line breaks, `Error` and names in error nodes left out; multi-line strings and block comments split per line, empty segments dropped; lengths in the negotiated encoding, relative encoding, no `resultId`. A range answer is the full answer's tokens that overlap the range (an empty range: those it lies in). A document not open gives null. |
| `src/completion.rs` | `textDocument/completion` and `completionItem/resolve` (CAS-DOC-61 §6): at a name (`cursor`), every reserved spelling of `Names::names()` but planned ones (aliases as their own items, `data.name` set), the 21 keywords and the user names visible at the offset (scope Document, or a Rule, Lambda or Block scope holding it; one per name, the innermost winning; a symbol occurring only in the typed name left out); after `::` the type names; nothing in strings, comments, numbers or elsewhere. Kinds Function, Constant, Keyword, TypeParameter, Variable; `detail` the docs signature label (`sin(Expr or Opt)`), "builtin", "constant", "syntax form", "keyword", "type", a function's first rule head, "variable", "parameter" or "local"; `sortText` `0` + label for user names, `1` + label for the rest, items sorted by it then label; each `textEdit` replaces the typed range with the label; `isIncomplete: false`. Resolve adds markdown: "Alias of …", the summary, the credit line of §8 (`credit`, shared with hover); items without data come back unchanged. |
| `src/signature_help.rs` | `textDocument/signatureHelp` (CAS-DOC-61 §7): the innermost call of `cursor` whose callee is one name; a reserved callee with a docs signature gives `<spelling as written>(<sig>)` split at top-level commas, with the summary; a user function one signature per rule (its head, whitespace collapsed). Parameter offsets in UTF-16 units of the label; `activeParameter` per signature (n < p: n; past the end: p - 1 after a spread `...`, else p; none when p = 0); `activeSignature` the first with p > n or a spread, else 0. Anything else gives null. |
| `src/hover.rs` | `textDocument/hover` (CAS-DOC-61 §8): at a name or a type (`cursor`) that is one occurrence of `Symbols::at`, markdown parts joined by blank lines over the occurrence's range. A reserved name with a docs record: a `cas` code block with the signature label (`signature_help::label`, the spelling as written) or the bare spelling, "`log` is an alias of `ln`.", the summary, **Examples** (at most 5, then "and N more"), **See also** (`Names::spelling`), **Notes** (one bullet each), the credit (`completion::credit`); a builtin without one: the code block alone; a syntax form without one, a planned name and a type: §8's fixed lines. A user name: "**function** `f`" (variable, parameter, local), then one code block with each definition's node text in text order (trailing whitespace trimmed, at most 5, each cut to 10 lines with "…", then "and N more"), or "*No definition in this document.*". Anything else gives null. |
| `src/outline.rs` | `textDocument/documentSymbol` (CAS-DOC-61 §9): `DocumentSymbol[]` in text order from the binding sites of user symbols. At the top level each binding of a global, Function (12) with `detail` the rule head (`Symbols::rules`, matched by `Definition.node`) for a rule's definition, else Variable (13), so `x := 1` then `x := 2` and `[a, b] := e` give two entries each; as children the binding sites of locals (block, `local`, `for`, Fill), Variable, under the first global entry whose range contains them, or top level when none does. `range` the definition's node, `selectionRange` its name; parameters and builtins' definitions left out. |
| `src/navigation.rs` | `textDocument/definition`, `/references`, `/prepareRename` and `/rename` (CAS-DOC-61 §9), at the name or type hover finds (`cursor`, then the occurrence of `Symbols::at` with that exact range). Definition: a user symbol's definition names in text order, else null. References: every occurrence of the symbol, reserved ones included, binding sites only with `includeDeclaration`. PrepareRename: a user symbol's occurrence and its text, else null. Rename refuses no user symbol ("`sin` is a name of the language and cannot be renamed", "no name to rename here"), a new name that does not lex as one `Ident` ("… is not a name", "… is a keyword"), a reserved one ("… (L7)"), and a capture: the renamed text is indexed again and must give the same occurrences (shifted), binding flags, symbol partition and the symbol's kind. The edits cover each occurrence not already spelled as the new name, in text order. |
| `src/worker.rs` | Jobs and their reports (`Report`: ids, the URI, JSON, hints and definitions with LSP positions, nothing of cas-core), `Runs` (`inline`, `limits`, `time`). A document's worker is a thread `cas-run` (8 MiB stack) spawned at its first run, looping over its own job channel in request order; documents run in parallel. It owns its session and ends when its sender is dropped (`didClose`, the server dropped). Next to its session it keeps each run's version and slice start, and the last run's version with its graphics' commands and whether each is 3D (`Live::kept`, at most 256, index the id; cleared when a run or a reset starts; a fresh session starts them anew). A plot job evaluates `graphic::resample` of each kept id under its interrupt (the window's `z` passed for a 3D graphic only), a non-graphic answer or an error giving `{id, error}` with the first warning or the error. A job installs its interrupt, runs its slice and builds the result, the hints and the definitions through one `LineIndex` of its text; with `Runs::time` a watchdog sets the interrupt of a run or a plot. A panic is caught: InternalError -32603 "the run failed: …; the document's session was reset", and a fresh session. |
| `src/run.rs` | `cas/run`'s params (`textDocument`, optional `range`; InvalidParams for a backward range) and its result: `version`, `stopped`, `statements` with ranges in the negotiated encoding, `status` (`ran`, `skipped`, `interrupted`, `notRun`), `result` (`input` cut to 65536 bytes, `latex`, display `mathml`, `graphics`) and `messages` with their fixes. A value that is a graphic or a flat list of them (`cas_core::graphic::graphics`, each read) has `latex` and `mathml` null, `input` its printed command(s), and `graphics` (CAS-DOC-63 §6) its first 64, ids counted across the run from 0, null past 256; any other value has `graphics` null. |
| `src/graphics.rs` | CAS-DOC-63 §6's graphic object (`id`, `view` with the 2.7 fields `z`, `ztick`, `zAxisUnit`, `zAxisColor`, `zAxisName`, `quaternion`, `texture`, `axesMode`, `items` with `kind`, `style`, `legend` and the kind's fields, `truncated`) from a `cas_core::graphic::Graphic`, shared by `cas/run` and `cas/plot`; kinds `curve`, `point`, `segment`, `line`, `vector`, `polygon`, `text`, `cells`, `surface` (`ranges`, `rows`, `cols`, `points` row-major with a hole's three nulls, `holes` pairs), `curve3d`, `segment3d`, `vector3d` (§13), `arc` (§15.3, pie's sectors): at most 262144 numbers per statement or plot (a surface 3 per sample, 2 per hole, 4 for its ranges), the item that would cross it cut at a run, cell or surface row boundary (the holes past the kept rows dropped), the rest dropped and `truncated` true; and `cas/plot`'s params. |
| `src/inlay_hints.rs` | `textDocument/inlayHint` (CAS-DOC-61 §19): one hint per statement `ran` or `interrupted` with a result (label "= " and its input) or an Error ("error: " and its text), cut to 80 characters with "…"; at the statement's end trimmed of trailing white space, after a `;` that follows on its line (cas-lang's range leaves the `;` out); `paddingLeft`, the full input or message as tooltip. The server keeps those whose position is in the requested range, ends included; `[]` once the document's version is not the run's. |
| `src/definitions.rs` | `cas/symbols` (CAS-DOC-61 §17): `Session::definitions()` by name, then kind (value, rule, assumption), then as made; a range only for a definition made by a run of the same version as the last run, and only while the document has it; `{ "version": null, "definitions": [] }` before a run or after a reset, null for a document not open. |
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
half-typed input, documents not open, and range requests. `tests/completion.rs` checks the
items at a name (user names and their scopes, reserved kinds and details, aliases, keywords, the
edit range, the order), after `::`, the empty answers, and resolve; `tests/signature_help.rs`
checks builtins (alias spelling, nested, half-typed, in a string, too many arguments), user rules
(spread, multi-line head, no parameters) and the null answers; both in both encodings over
non-ASCII text. `tests/hover.rs` checks a giac record amended by a note (`newton`), an
overlay-only record (`erfinv`), an alias (`log`), a function with two rules, a parameter, locals
by `local`, assignment and loop, a variable with no definition, a type after `::` and the null
answers, the markdown written by hand from the docs files. `tests/outline.rs` checks globals
(reassignment, a list assignment, a function's plain assignment), two rules, block and lambda
locals, a top-level block, a curried rule, a Fill target, half-typed text, builtins and
non-ASCII text in both encodings; `tests/navigation.rs` checks definition, references (with and
without the declaration), prepareRename and rename over the same kinds of names, and every
refusal (a reserved name or alias, no name, a keyword's spot, not a name, a keyword, a reserved
new name, capture inward and outward, the same name giving no edits). `tests/run.rs` runs
documents inline (`Runs { inline: true, .. }`, answers from `settle`): whole and ranged runs in both
encodings, each status reachable inline, results with LaTeX and MathML, messages with fixes, a
cancel and an interrupt of a queued run, `cas/reset`, the errors, and `workspace/executeCommand` in
both argument forms with its cancel and errors; graphics field by field (a curve's view, style and
runs, a filled `plotarea` polygon, a list of graphics and ids across statements, a surface, a space
curve, a pie's arcs and its null `axesMode`), `cas/plot`'s re-sample (the new view, the same sample
count, a given `y`; a surface over a new window with `z`, its grid kept; `z` ignored for a 2D graphic),
stale plots (no run, another version,
an id not kept, after `cas/reset`) and refused params. `tests/hints.rs` checks inlay hints (positions in
both encodings, a ranged run, the range filter, `[]` before a run, after a stopped run, an edit and a
reopen), `cas/symbols` (each kind, the order, the version rule after an edit and a new run, a
reset) and the refresh (with and without the capability, numbered ids, answers consumed); with
`refreshSupport` the `run` helper expects the refresh after each response. `tests/threads.rs` runs them
on worker threads (`Server::new()`) with §23's spin, a loop that ends only when stopped: hover
and completion answered while it runs, a cancel (-32800 with the run as `data`), `cas/interrupt`,
the session kept across a stop and cleared by `cas/reset`, two documents in parallel,
`didClose` during a run, and `cas/interrupt` of a `cas/plot` whose re-sample spins (-32800). Each stop is sent as soon as the run is queued, since the per-job flag is
never lost, and the spin's status may be `interrupted` or `notRun`; every wait is
`reports().recv_timeout(20 s)`. Unit tests in `src/worker.rs` check a panicking job and the kept graphics (a run replaces them,
a reset drops them, another version is stale); two in `src/graphics.rs` check the number cap (a curve cut at a run, a surface at a row). `tests/stdio.rs`
runs the built binary over stdio through initialize, didOpen, codeAction, a run, a cancelled spin,
shutdown while a spin runs in a second document, and exit, and checks exit status 0; every wait
is bounded at 20 s, so a stuck server fails the test instead of hanging the job. Locally: `cargo build -p cas-lsp --all-targets`, clippy and fmt.

## Editors

Build the server with `cargo install --path crates/cas-lsp` (repository root); the editors below
find `cas-lsp` on the PATH. Files use the extension `.cas`.

- VS Code: the extension in `editors/vscode/` (TextMate grammar and client); see
  [editors/vscode/README.md](../../editors/vscode/README.md).
- Neovim 0.11 or later (`init.lua`); semantic tokens give the colours:

  ```lua
  vim.filetype.add({ extension = { cas = 'cas' } })
  vim.lsp.config('cas_lsp', { cmd = { 'cas-lsp' }, filetypes = { 'cas' }, root_markers = { '.git' } })
  vim.lsp.enable('cas_lsp')
  ```

  Results show as inlay hints once they are on (`vim.lsp.inlay_hint.enable(true)`); the
  server refreshes them after each run. Run a buffer with the custom request `cas/run`:

  ```lua
  local client = vim.lsp.get_clients({ bufnr = 0, name = 'cas_lsp' })[1]
  client:request('cas/run', { textDocument = { uri = vim.uri_from_bufnr(0) } }, function() end, 0)
  ```

  CI's `neovim` job checks all of this in headless Neovim with `editors/nvim/check.lua`, then runs
  every file of the `examples/` corpus against its expected statuses (`examples/README.md`).

- Helix (`languages.toml`); diagnostics, completion and the rest work, but Helix has no semantic
  tokens, and with no tree-sitter grammar it shows no colours:

  ```toml
  [language-server.cas-lsp]
  command = "cas-lsp"

  [[language]]
  name = "cas"
  scope = "source.cas"
  file-types = ["cas"]
  comment-tokens = "//"
  block-comment-tokens = { start = "/*", end = "*/" }
  language-servers = ["cas-lsp"]
  ```

- Zed: no snippet. A new language in Zed needs an extension that names a tree-sitter grammar, and
  the language has none yet (Gen 2).
