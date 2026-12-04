# The desktop app (app/) — operations

Design contract: Lific page CAS-DOC-62 (§1 layout, §2 Rust side, §8 tests, §9 CI job, §10 dependencies).
Layout and testing: `app/README.md`.

## Where it runs
- Only on CI, job `app` in `.github/workflows/ci.yml` (runs-on `ubuntu-24.04`, pinned: the job needs the
  system WebKitGTK). The dev machine has no `libwebkit2gtk-4.1-dev`, so no `cargo build/check/clippy/test`
  in `app/src-tauri` locally; the app, cas-lsp, vitest, WebdriverIO and tauri-driver never run locally (R74).
- Local, allowed: in `app/` `npm install` (to write the lockfile), `npm ci`, `npx tsc --noEmit -p .`,
  `npx tsc --noEmit -p e2e`; `cargo fmt --check` and `cargo update --workspace` on
  `app/src-tauri/Cargo.toml` (resolution only; keeps the other pins, where `generate-lockfile` bumps them all).
- app/src-tauri has its own `[workspace]` and `Cargo.lock`; the root `members = ["crates/*"]` never matches it,
  so no root job or the local gate needs a GUI library.

## CI packages (apt, unpinned)
`m4 libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev webkit2gtk-driver xvfb mesa-utils`. Not pinned: noble-updates
keeps only the newest build. The job prints `dpkg-query -W libwebkit2gtk-4.1-0 webkit2gtk-driver`; 2.52.6-0ubuntu0.24.04.1
on 2026-11-30 at the plan, 2.52.6-0ubuntu0.24.04.2 on CI from T3 on (CI 46452796013). `webkit2gtk-driver` provides `/usr/bin/WebKitWebDriver`, passed to tauri-driver as `--native-driver`.

## Environment variables
- `CAS_LSP_PATH`: the cas-lsp binary the app starts; unset or empty means `cas-lsp` beside the app's executable
  (the sidecar copy). CI sets it to `$GITHUB_WORKSPACE/target/debug/cas-lsp`.
- `CAS_APP_PICK_PATH`: the path the Open/Save picker returns in tests instead of the native dialog (T5).
- `CAS_APP_PICK_SVG`, `CAS_APP_PICK_PNG`: the paths the graph view's Export SVG / Export PNG picker returns in
  tests (2.8 T7, CAS-DOC-62 §17); CI sets `$RUNNER_TEMP/cas-app/graph.svg` and `graph.png`. Export writes through
  the Rust command `write_bytes`; the file name the dialog suggests is `graph-line<N>.<ext>`; 3D exports PNG only.

## GL environment (graphs, CAS-DOC-62 §18)
- Lever 1 in use: the wdio step runs `xvfb-run -a -s "-screen 0 1280x1024x24"` (a 24-bit screen; the default 8-bit
  one has no GL visual WebKit can use). No `WEBKIT_*` or `LIBGL_*` variables (levers 2-4) are set.
- The step "GL renderer under xvfb" (`xvfb-run -a -s "-screen 0 1280x1024x24" glxinfo -B`, apt `mesa-utils`) logs the
  Mesa renderer before wdio.
- Scenario graph-webgl logs `webgl renderer: <string> colours: <n>`. WebKitGTK masks the string ("Apple GPU"); the
  real renderer is glxinfo's line: `llvmpipe (LLVM 20.1.2, 256 bits)`, Mesa 25.2.8 (CI 47306434197, 126 colours).
- CSP (tauri.conf.json): `img-src ... blob:` for Plotly's PNG export; `connect-src 'self' ipc: http://ipc.localhost` for
  Tauri's IPC fetch (without it IPC falls back to postMessage after a violation, C0188). No `unsafe-eval`: the
  gl3d bundle's one `new Function` is an unreachable globalThis fallback. WebGL notes: C0189.

## The sidecar
tauri-build fails any cargo command in app/src-tauri when `bundle.externalBin` is missing, so the job first copies
`target/debug/cas-lsp` to `app/src-tauri/binaries/cas-lsp-$(rustc --print host-tuple)` (gitignored, generated).

## Frontend build before cargo
tauri-codegen 2.8.0 panics in `generate_context!` when `frontendDist` (`../dist`) is missing and there is no
`devUrl`, so the job runs `npm run build` before clippy and `cargo test` in app/src-tauri.

## Pins
- Rust: tauri 2.13.0, tauri-build 2.8.0, tauri-plugin-dialog 2.8.4 with `default-features = false, features = ["xdg-portal"]`
  (C0153) (Cargo.lock); toolchain stable, rust-version 1.92; tool tauri-driver 2.2.0
  (`cargo install --version 2.2.0 --locked`).
- npm (package-lock.json): @tauri-apps/api and @tauri-apps/cli 2.13.0, vite 8.4.0, typescript 7.0.2, vitest 5.1.2,
  jsdom 31.0.1, webdriverio and @wdio/* 9.33.1, @types/node 24.19.4; the editor (T4, CAS-DOC-62 §11): @codemirror/lsp-client
  6.3.1, state 6.7.6, view 6.44.2, commands 6.11.2, autocomplete 6.20.4, lint 6.9.8 (traps: C0151, C0152); katex 0.19.1 (T6, CAS-DOC-62 §6); plotly.js-gl3d-dist-min 4.3.1 (2.8 T2, CAS-DOC-62 §13). Node 24 on setup-node (WebdriverIO needs
  `>=24.22.1 <25`).
- Actions: checkout@v7, setup-node@v7, dtolnay/rust-toolchain@stable, Swatinem/rust-cache@v2, upload-artifact@v7.

## Screenshots
Every scenario saves `app/e2e/out/<scenario>.png` (`<scenario>-failed.png` on a failure); the job uploads
`app/e2e/out/` as artifact `app-e2e` (14 days, also on failure). Fetch:
`gh run download <run-id> -n app-e2e -D .run/<phase>/screenshots`.

## A hanging e2e step
Cancel the run and diff its log against the last green one (C0078). The wdio step has `timeout 1200` (was 900 until 2.8 T10): 19 specs take
599-606 s warm (CI 47355365410, 47358180002). Job `timeout-minutes: 45` stays: warm runs take about 13 min; no cold run
measured yet.
