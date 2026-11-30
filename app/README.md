# cas-app

The cas desktop app: a Tauri 2 window whose page talks to `cas-lsp` over the
LSP base protocol, framed in Rust (CAS-DOC-62). Licence GPL-3.0-only.

## Layout

```
app/
  package.json, package-lock.json   npm (`npm ci` on CI; the lockfile only through npm)
  tsconfig.json                     src/, test/, vite.config.ts (bundler resolution, es2022, strict, dom)
  vite.config.ts                    the build to dist/ and vitest's config (jsdom)
  index.html
  src/types.ts                      cas-lsp's wire shapes (CAS-DOC-61 §17)
  src/transport.ts                  IpcTransport: the editor client's Transport over Tauri's IPC
  src/cas.ts                        the methods-version check and the cas/* requests
  src/editor.ts                     CodeMirror 6 and its LSPClient (@codemirror/lsp-client 6.3.1) over the transport
  src/semantic.ts                   our semantic-tokens extension: decodeTokens and the cas-tok-* marks
  src/main.ts, src/style.css        the page: #run, #status, the #server-exited banner, #editor and #results
  test/<module>.test.ts             vitest units
  e2e/tsconfig.json                 node, @wdio/globals and mocha types
  e2e/wdio.conf.ts                  WebdriverIO through tauri-driver
  e2e/specs/<scenario>.e2e.ts       one file per scenario
  e2e/out/                          screenshots written by a run (gitignored)
  src-tauri/Cargo.toml, Cargo.lock  package cas-app, its own [workspace]; the lockfile from cargo
  src-tauri/build.rs                tauri_build::build()
  src-tauri/tauri.conf.json         window, CSP, frontendDist ../dist, externalBin binaries/cas-lsp
  src-tauri/capabilities/default.json   the main window, core:default only
  src-tauri/icons/icon.png          32x32 placeholder
  src-tauri/src/main.rs             builder, state, the Exit hook
  src-tauri/src/server.rs           finding cas-lsp, spawning it, framing, server_start and server_send
  src-tauri/binaries/, gen/, target/    written by CI and the build (gitignored)
```

The root workspace (`members = ["crates/*"]`) never sees `app/src-tauri`, so the
root jobs and the local gate need no GUI libraries.

## The IPC

- `server_start(onMessage: Channel<string>) -> string`: kills a running child,
  starts cas-lsp, and returns the path of the binary as a plain string. There is
  no `ServerInfo { path }` struct because the app has no serde dependency.
  Every server message goes to the Channel whole. When the server ends, one
  synthetic message follows:
  `{"jsonrpc":"2.0","method":"cas-app/serverExited","params":{"code":…,"reason":"eof|bad message: …|signal"}}`.
  The transport hands it to `onExit` and never to a subscriber.
- `server_send(message: string)`: writes one framed message.
- cas-lsp is `CAS_LSP_PATH` when that is set and not empty, otherwise `cas-lsp`
  beside the app's executable (the sidecar).

## Tests

1. Rust units (`cargo test --locked` in src-tauri/): the framing and `server_path`.
2. vitest (`npx vitest run`, jsdom): transport, cas and semantic (decodeTokens). Every IPC call is mocked
   with `mockIPC`. mockIPC passes the invoke args through unchanged, so
   `server_start`'s payload carries the Channel object, and the tests deliver
   server messages by calling its `onmessage`. The transport needs no
   channel-factory argument.
3. WebDriver e2e (`npx wdio run e2e/wdio.conf.ts`): tauri-driver 2.2.0 in front
   of /usr/bin/WebKitWebDriver drives `src-tauri/target/debug/cas-app`.
   Scenario `shell` waits until `#status` carries `data-cas-version` and then
   checks that it is `1` and that the text is `cas-lsp <version>`. It saves
   e2e/out/shell.png.
   Scenario `editor` types the fixture (editors/nvim/fixture.cas without its
   final newline) through WebDriver keys, pressing Escape before each Enter,
   and checks the error mark on line 4 (text and gutter), the `cas-tok-function`
   and `cas-tok-number` colours on line 1, a hover containing `f(x)` on line
   3's `f`, `sin` offered after `si`, and Run's `100` for line 3 in `#results`.
   It saves e2e/out/editor.png.

## CI

The `app` job in .github/workflows/ci.yml runs on ubuntu-24.04, which provides
WebKitGTK 4.1 and webkit2gtk-driver. It builds cas-lsp and copies it to
`src-tauri/binaries/cas-lsp-<host triple>`, because tauri-build requires the
externalBin file to exist. It then installs tauri-driver and runs these steps:

- `npm ci`, both type checks, vitest, and `npm run build`
- `cargo fmt --check`, clippy with `-D warnings`, and `cargo test`
- `npx tauri build --debug --no-bundle`
- the e2e run inside `xvfb-run`

It uploads e2e/out/ as the artifact `app-e2e`. The vite build runs before clippy
and test because tauri's `generate_context!` panics when `frontendDist`
(`../dist`) does not exist and no devUrl is configured (tauri-codegen 2.8.0,
src/context.rs:176-191).

## What runs locally

The development machine has no WebKitGTK, so these run locally:

- `npm ci`
- `npx tsc --noEmit -p .` and `-p e2e`
- `cargo fmt --check --manifest-path app/src-tauri/Cargo.toml`
- `cargo generate-lockfile --manifest-path app/src-tauri/Cargo.toml` (resolution only)

These run only on CI:

- any `cargo check/build/clippy/test` in src-tauri/
- vitest
- the app itself, tauri-driver and wdio
