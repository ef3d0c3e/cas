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
  src/files.ts                      Open and Save: fileUri, openDocument, saveDocument (each returns the path, or
                                    null when cancelled); graph export: imageBytes,
                                    exportImage (pick_path svg|png, write_bytes) (the only other IPC caller)
  src/cas.ts                        the methods-version check and the cas/* requests
  src/editor.ts                     CodeMirror 6 and its LSPClient (@codemirror/lsp-client 6.3.1) over the transport;
                                    setDocument swaps the LSP plugin in a Compartment (didClose old, didOpen new), select,
                                    onChange (every text change); the client's extensions are languageServerExtensions'
                                    parts without signatureHelp(), plus semantic.ts and signature.ts
  src/signature.ts                  the signature tooltip (CAS-716): textDocument/signatureHelp on the server's trigger
                                    characters, asked again on each edit or cursor move while open, closed on a null
                                    answer, Escape or blur; below the line (above: false), the active parameter in
                                    span.cas-sig-active (signatureDom, test/signature.test.ts)
  src/title.ts                      the document's name for span#file and the window title, ` •` / `• ` when the text
                                    differs (Text.eq) from the last opened or saved text (CAS-715, test/title.test.ts)
  src/results.ts                    the results pane: statements, MathML (XML-parsed, entities mapped, imported) or input
                                    text, messages, clicks that select only while fresh, the stale class and label;
                                    KaTeX 0.19.1 renders `latex` instead only when the MathML holds a FALLBACK_KINDS
                                    element (`mfenced`, a script's bare-text `mrow`) and `latex` is not null; results
                                    start at the pane's left edge (MathML keeps display="block", laid out inline-block);
                                    once in the page, a `.math` wider than the pane with `latex` is re-rendered as inline
                                    KaTeX (it breaks at top-level operators) and gets class `wrapped`; without `latex`
                                    it scrolls; a null result shows its own text dimmed (span.source, one line,
                                    ellipsis), cut by its range from the text at Run (sourceText; CAS-714)
  src/symbols.ts                    the symbols view: one row per cas/symbols definition in the server's order
                                    (data-name, data-kind; name, kind, text), clicks that select only while fresh,
                                    "No document" for a null answer, the stale class and label (test/symbols.test.ts)
  src/semantic.ts                   our semantic-tokens extension: decodeTokens and the cas-tok-* marks;
                                    `.cm-content[data-cas-tokens]` is "fresh" once the marks come from the current
                                    doc's tokens, "pending" from creation and after each change
  src/figure.ts                     pure: one statement's graphics as one Plotly figure, figure(graphics, mode) ->
                                    {data, layout, config, is3d, empty, truncated} (§14); 2.8 T2 draws curve and
                                    surface (filled mesh3d, wire-mesh scatter3d, meta {rows, cols}); T3 point, segment,
                                    line (clipLine to the window, meta {line}), vector (layout.annotations), polygon,
                                    text, merges adjacent equal items, and the 2D axes from the view; T4 cells (one
                                    filled trace per decided colour, undecided at 0.4; outlines in 3D) and arc (filled
                                    sector or arc, ≤ 1° a step; arc and radii in 3D); T6 curve3d, segment3d,
                                    vector3d (shaft and cone), 2D items at z=0, dark surfaces on Plotly's palette,
                                    scene axes, the quaternion camera (camera(q)); skips unknown kinds; 2.9 T6 grows
                                    the 2D window to hold vectors and texts (markWindow), undecided cells beside a
                                    curve at 0.15 out of the legend, a legend name once (legendgroup); 2.9 T7: ticks
                                    from xtick/ytick/ztick only (gl_*_axis_unit sets none, CAS-767), 2D titles
                                    automargin with standoff 8, an axis colour on the other axis's zero line, inline
                                    3D with no margin, 4 ticks and a nearer camera, the 3D view's hovermode off;
                                    2.9 T13: fitCamera backs the view's 3D eye off by max(1, 1.1·h/w) of the scene
                                    area (graphs.ts relayouts it after the draw, CAS-770)
  src/graphs.ts                     Plotly.js (plotly.js-gl3d-dist-min 4.3.1, imported on the first graphic): inline
                                    figure.graphic[data-line][data-state] rows (2D a static plot, 3D an off-screen
                                    plot taken as a PNG, one at a time), the graph view section#graph, and the seam
                                    window.casGraphs {figures, requests, csp, webgl, prove(), relayout(), camera()}
                                    (§15, §18);
                                    the graph view re-clips line traces on plotly_relayout and re-samples a 2D zoom
                                    or pan through cas/plot (§16), redrawn with Plotly.react at the user's ranges;
                                    #export-svg/#export-png export the view (§17; 3D: PNG only, SVG disabled),
                                    #graph[data-export] = `<svg|png|cancelled|failed> <n>` once an export ends;
                                    inline rows 220 px (2D) and 320 px (3D, the row box sized to its PNG); in a 3D
                                    view the hovered point shows in span#graph-hover inside #graph (2.9 T7)
  src/resample.ts                   the re-sample controller, no Plotly (§16): 300 ms debounce, sequence counter,
                                    latest-and-same-run-only apply, pending/fresh/stale/stopped/error, nothing while
                                    a run is pending or for 3D; requests recorded {seq, ids, window, outcome}
  src/plotly.d.ts                   our types for the Plotly calls we make (no @types/plotly.js)
  src/main.ts, src/style.css        the page: #open, #save, #run, #stop, #reset, #file, #status, the #server-exited banner,
                                    #editor, #results above #symbols in #side, and #graph while open
  test/<module>.test.ts             vitest units
  e2e/tsconfig.json                 node, @wdio/globals and mocha types
  e2e/wdio.conf.ts                  WebdriverIO through tauri-driver
  e2e/helpers.ts                    the fixture, the gallery, editorText, enter, type, token, twoFrames, shoot,
                                    mathBoxes, openFixture, openText, cursorLine, runAndWait
  e2e/gallery.cas                   one statement per MathML construct (§6); the last has no MathML (over the cap)
  e2e/graphs2d.cas                  the 2D graphics gallery (scenario 15): one plot command or mark per line
  e2e/resample.cas                  scenario 17: plotfunc(1/x, x = -2 .. 2) and a plotparam arc
  e2e/surface.cas                   scenario 18: surfaces with poles and holes, a parametric surface, two space
                                    curves, frame_3d and a gl_quaternion camera, one per line
  e2e/regions.cas                   the regions and statistics gallery (scenario 16): plotarea, plotinequation,
                                    plotimplicit, plotcontour, plotdensity, histogram, bar_plot, pie, boxwhisker,
                                    scatterplot, linear_regression_plot, one per line
  e2e/specs/<scenario>.e2e.ts       one file per scenario; graph-webgl.e2e.ts (scenario 14) proves the 3D scene's
                                    live WebGL context and read-back colours through casGraphs.prove();
                                    graphs-2d.e2e.ts (scenario 15) checks e2e/graphs2d.cas's handed traces, arrows,
                                    labels and axes (ends inside the ranges, titles clear of tick labels, a coloured
                                    axis keeping its ticks), then a click opens the graph view; regions.e2e.ts (scenario
                                    16) checks e2e/regions.cas's fills and opacities, cell traces (decided, undecided
                                    at 0.4, at 0.15 beside a curve), the contour named once, bar names under the
                                    top, pie sectors and labels, axesMode 2/3/4, shoots e2e/out/regions*.png and
                                    the graph view of the inequation (graph-view-regions.png); resample.e2e.ts
                                    (scenario 17) zooms the graph view through casGraphs.relayout(), waits on
                                    #graph[data-state="fresh"][data-seq], checks the one cas/plot per window, the
                                    denser samples inside it, the pole gap, the debounce, a plotparam pan (data
                                    unchanged) and that Reset closes the view (resample-before.png, resample.png);
                                    surface.e2e.ts (scenario 18) checks e2e/surface.cas's inline PNGs (320 px, each
                                    inside its row), the hover readout inside #graph, pole and
                                    hole cuts, space-curve runs, frame_3d's cones and the quaternion camera, turns
                                    the graph view through casGraphs.relayout() and reads casGraphs.camera() back
                                    with no cas/plot (surface-inline.png, surface-inline-4..8.png with each of
                                    lines 4-8 scrolled to the top, surface.png, surface-frame.png);
                                    export.e2e.ts (scenario 19) exports a 2D view to SVG (`<svg`, scatterlayer) and
                                    PNG (signature, IHDR = the view's size) and a 3D view to PNG with #export-svg
                                    disabled, reading the files back from CAS_APP_PICK_SVG/PNG (export.png; the
                                    files shown decoded as a page overlay: export-svg.png, export-png.png,
                                    export-png-3d.png); corpus.e2e.ts (scenario 20) runs every file of
                                    examples/expected.txt in one session and checks each row's data-status
                                    against it (corpus-<file>.png)
  e2e/out/                          screenshots written by a run (gitignored)
  src-tauri/Cargo.toml, Cargo.lock  package cas-app, its own [workspace]; the lockfile from cargo
  src-tauri/build.rs                tauri_build::build()
  src-tauri/tauri.conf.json         window, CSP, frontendDist ../dist, externalBin binaries/cas-lsp
  src-tauri/capabilities/default.json   the main window, core:default only
  src-tauri/icons/icon.png          32x32 placeholder
  src-tauri/src/main.rs             builder, state, the Exit hook
  src-tauri/src/server.rs           finding cas-lsp, spawning it, framing, server_start and server_send
  src-tauri/src/files.rs            read_text, write_text, write_bytes, pick_path (tauri-plugin-dialog from Rust)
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
- `read_text(path) -> string` and `write_text(path, text)`: `std::fs`, so no
  tauri-plugin-fs scopes; an error is the Err string, shown in `#status`.
- `write_bytes(path, bytes: number[])`: graph export (CAS-DOC-62 §17); serde reads
  the number array into `Vec<u8>`, so no base64 and no tauri-plugin-fs.
- `pick_path(kind: "open" | "save" | "svg" | "png", name?) -> string | null`: async, so the native
  dialog blocks a worker, not the main thread. The kind's test variable, when set and
  not empty, is the answer (`pick_env`, `pick_override`; the e2e job sets them):
  `CAS_APP_PICK_PATH` for open and save, `CAS_APP_PICK_SVG` and `CAS_APP_PICK_PNG`
  for export. Otherwise tauri-plugin-dialog =2.8.4 with the kind's `filter` ("CAS"
  ["cas"], "SVG image" ["svg"], "PNG image" ["png"]; export suggests
  `graph-line<N>.<ext>`), called from Rust only, so the
  capability grants no dialog permission and there is no npm
  @tauri-apps/plugin-dialog. It is built with `default-features = false,
  features = ["xdg-portal"]`: the default gtk3 backend needs rfd's gtk-sys 0.18,
  which conflicts with tauri 2.13's gtk-sys 0.19 (one `links = "gtk-3"` only), so
  the Linux dialog goes through the XDG desktop portal. `null` is a cancel.
- Open picks, reads and calls `setDocument(fileUri(path), text)`. Save on an
  untitled document picks, writes `editor.text()` and switches the URI the same
  way; a file document writes to its path. A file URI is `file://` plus each path
  segment `encodeURIComponent`'d. On a restart the client reopens the current
  document (its URI and text).

## Tests

1. Rust units (`cargo test --locked` in src-tauri/): the framing, `server_path`, the write and escape helpers,
   `pick_override`, `pick_env` and `filter` per kind, and a `write_bytes` round trip.
2. vitest (`npx vitest run`, jsdom): transport, cas, semantic (decodeTokens), files (a cancelled pick
   does nothing, Save writes the editor's text, an untitled Save picks then switches URI, fileUri with spaces
   and `#`, imageBytes for SVG and PNG data URLs, exportImage's pick_path kind and name, its write_bytes
   bytes as a plain array, a cancelled export writing nothing) and results (each status, MathML imported without innerHTML, bad MathML and null mathml fall back
   to input, `(cut)`, evaluator results, severities, clicks only while fresh, stale, a failed run, null fields
   as absent, a too-wide `.math` re-rendered as inline KaTeX only when it has latex, a null result's
   `.source` text cut from the text at Run) and title (label and title before and after an edit and a
   save, clean again when undone to the saved text) and signature (signatureDom marks the active
   parameter by offsets or label string, nothing past the last parameter) and symbols (the server's order, kinds and cells, a null range, stale by version and by edit,
   an edit during the request, a null answer, no definitions) and resample (fake clock and cas/plot: the
   debounce, out-of-order answers dropped, -32801 stale until the next run, -32800 stopped, -32602's message,
   nothing while a run is pending, nothing for 3D, an old version's answer dropped); cas includes cas/plot's params. Every IPC call is mocked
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
   From T5 the scenarios load the fixture through `openFixture()` (helpers.ts):
   it writes it to `CAS_APP_PICK_PATH` with fs and clicks `#open`. Each ends with
   two animation frames and e2e/out/<scenario>.png:
   `open-save` (four lines shown; ` + 2` typed at the end of line 3, Save, the
   file read back equals the editor's text; `#file` text and `data-dirty` and
   `browser.getTitle()` after Open, after the edit (shot open-save-dirty) and
   after Save), `completion` (`si` offers `sin`),
   `hover` (`sin` in a typed `sin(x)`: `.cm-tooltip-hover .cm-lsp-hover-tooltip`
   non-empty and containing `sin`; line 3's `f`: containing `f(x)`), `signature`
   (`f(` shows `.cm-lsp-signature-tooltip` naming `f`, its top below line 5's
   bottom, `cas-sig-active` `x`; after a typed `h(a, b) := a*b`, `h(1, ` marks `b`),
   `diagnostics` (one `.cm-lint-marker-error`, line 4 the only line with
   `.cm-lintRange-error`/`.cm-lintPoint-error`; hovering the marker shows a
   non-empty `.cm-tooltip-lint .cm-diagnosticText`) and `colouring` (line 1's `f`
   `cas-tok-function`, `2` `cas-tok-number`, different computed colours).
   T6 adds `run` (lines 1-2 ran and show `.source` `f(x) := x^2 + 1` and
   `y := f(3);`; line 3 ran with math `100`; one severity-1 message on line 4,
   whose click puts the cursor on line 4), `stop` (the spin statement, Run, busy
   pane, `Running…`, Stop; status `interrupted` or `notRun`; then `1 + 1` shows
   `2`), `gallery` (e2e/gallery.cas: one `math` per statement, the last input
   text) and `stale` (an edit after a run adds `stale` and the label; clicking
   line 3 leaves the cursor on line 1).
   Every scenario's screenshot goes through `shoot(name)` (helpers.ts): it waits
   for `.cm-content[data-cas-tokens="fresh"]`, asserts a `cas-tok-` span when
   the editor has text, then two animation frames and e2e/out/<name>.png. `run`
   and `gallery` check each result starts within 4 px of its `.value`'s left;
   `gallery` checks `expand((x + y)^12)` is KaTeX `.math.wrapped`, no wider than
   its box and over two text lines tall.
   T7 adds `symbols` (after a run `#symbols` rows are exactly f, rule,
   `f(x) := x^2 + 1` then y, value, `10`; clicking y's row puts the cursor on
   line 2, f's on line 1; an edit adds `stale` and the label).
   Scenario `corpus` (corpus.e2e.ts, CAS-768) opens every file of
   examples/expected.txt (`<file> <source> [<line0>:<status>...]`) in manifest
   order, one `it` per file in one session, runs it and waits until `#results`
   is neither busy nor `stale` and has statements. It checks no `.run-error`,
   `#server-exited` hidden, `data-cas-version` `1`, each row's `data-status`
   against the manifest (unlisted lines `ran`, every listed line a row; all
   mismatches in one failure), then waits until no `figure.graphic` is
   `pending` and saves e2e/out/corpus-<file without .cas>.png.

## CI

The `app` job in .github/workflows/ci.yml runs on ubuntu-24.04, which provides
WebKitGTK 4.1 and webkit2gtk-driver. It builds cas-lsp and copies it to
`src-tauri/binaries/cas-lsp-<host triple>`, because tauri-build requires the
externalBin file to exist. It then installs tauri-driver and runs these steps:

- `npm ci`, both type checks, vitest, and `npm run build`
- `cargo fmt --check`, clippy with `-D warnings`, and `cargo test`
- `npx tauri build --debug --no-bundle`
- `glxinfo -B` under a 24-bit xvfb screen (apt `mesa-utils`), logging the GL renderer
- the e2e run inside `timeout 1200 xvfb-run -a -s "-screen 0 1280x1024x24"`, with `CAS_LSP_PATH`,
  `CAS_APP_PICK_PATH`, `CAS_APP_PICK_SVG` and `CAS_APP_PICK_PNG` set (docs/ops/app.md); 19 scenarios take
  about 600 s warm

It uploads e2e/out/ as the artifact `app-e2e`. The vite build runs before clippy
and test because tauri's `generate_context!` panics when `frontendDist`
(`../dist`) does not exist and no devUrl is configured (tauri-codegen 2.8.0,
src/context.rs:176-191).

## What runs locally

The development machine has no WebKitGTK, so these run locally:

- `npm ci`
- `npx tsc --noEmit -p .` and `-p e2e`
- `cargo fmt --check --manifest-path app/src-tauri/Cargo.toml`
- `cargo update --workspace --manifest-path app/src-tauri/Cargo.toml` after a new dependency
  (resolution only, keeps the other pins; `generate-lockfile` would bump everything)

These run only on CI:

- any `cargo check/build/clippy/test` in src-tauri/
- vitest
- the app itself, tauri-driver and wdio
