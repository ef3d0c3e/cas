# cas-vscode

The VS Code extension of the surface language (CAS-DOC-61 §14): the TextMate grammar
`source.cas` for `.cas` files and a client that starts `cas-lsp` over stdio. Not published.

## Install

1. Build the server: `cargo install --path crates/cas-lsp` (repository root), or set
   `cas.server.path` to the binary.
2. Build the extension here: `npm ci && npx tsc -p .`
3. In VS Code, run "Developer: Install Extension from Location" on this folder, or start
   `code --extensionDevelopmentPath=<path to editors/vscode>`.

## Commands

- "CAS: Run" (`cas.runDocument`, the play button in a cas editor's title bar): runs the active
  document, or only its selection when one is made, through the server's `cas.run` command. The
  results show as inlay hints once the server refreshes them. A run that was stopped puts
  "CAS: stopped" in the status bar for 5 s, and a failed run shows the server's message.
- "CAS: Stop" (`cas.stop`): sends `cas/interrupt` for the active document, which stops its
  running and queued runs. Each stopped run still answers, with what it ran.

## Settings

- `cas.server.path` (default `cas-lsp`): path of the cas-lsp binary; the default finds it on the PATH.
- `cas.trace.server` (`off`, `messages`, `verbose`; default `off`): traces the client's messages.

## Files

- `src/extension.ts`: `activate` registers the two commands and starts the `LanguageClient`,
  `deactivate` stops it.
- `syntaxes/cas.tmLanguage.json`: the grammar, following crates/cas-lang/src/lexer.rs.
- `language-configuration.json`: comments, brackets, auto-closing and surrounding pairs.
- `test/grammar/*.cas`: `SYNTAX TEST` files, run on CI by `npm run test:grammar`
  (textmate-grammar-test); CI also runs `npx tsc --noEmit -p .`.
