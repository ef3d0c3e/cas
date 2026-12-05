<!-- lific:begin -->
## Issue tracking: Lific

This project tracks its work in Lific.

> Replace `APP` with this repo's project identifier. Run `lific project list` to find it.

Use the Lific MCP tools for issues, pages, and plans when they are connected. Use the `lific` CLI for work that needs this machine. The MCP server can run on another host, so it cannot see your files, working directory, or git history. The CLI also has every data command, for when MCP is not connected. Add `--json` for machine-readable output:

```bash
lific issue list --project APP --json      # browse issues
lific issue get APP-1                       # one issue with relations
lific issue update APP-1 --status done      # close an issue
lific search "auth flow" --project APP      # full-text search
```

Rules:
- When you finish an issue, set its status to `done`.
- File each issue in the right module, and keep it to one change.
- Use a plan for work that spans sessions.
- An issue assigned to a person (`for:` in lists) is theirs. Take only unassigned issues.
<!-- lific:end -->

## Tests and fuzzing run on GitHub Actions only

Never run `cargo test`, `cargo fuzz` or the benchmarks on this machine. They run
on GitHub Actions: `.github/workflows/ci.yml` (format, clippy, tests, the giac `oracle`
tests, a nightly check of the fuzz crate, and `editors`: node 24, `npm ci`,
`tsc --noEmit` and the TextMate grammar tests of `editors/vscode/`; `neovim`: a pinned
headless Neovim runs `editors/nvim/check.lua` against the built `cas-lsp`, its fixture
and the `examples/` corpus; `app`, on
ubuntu-24.04: `app/`'s type checks and vitest, `cargo fmt --check`, clippy and `cargo test` on
`app/src-tauri`, then WebdriverIO through tauri-driver inside `xvfb-run`, with the screenshots in the
`app-e2e` artifact) and `.github/workflows/fuzz.yml` (every libFuzzer
target, one job per target, ten minutes each), both on every push; a longer or
narrower fuzz run is
`gh workflow run fuzz.yml -f time_per_target=<seconds> [-f targets="<names>"]`.
Local `cargo check` and `cargo build` are fine, and so are `npm ci` and
`npx tsc --noEmit -p .` in `editors/vscode/` (its `package-lock.json` is
generated, never hand-edited); the grammar tests run on CI only. In `app/`, only `npm ci`,
`npx tsc --noEmit -p .` and `-p e2e`, and `cargo fmt --check` / `cargo generate-lockfile` on
`app/src-tauri/Cargo.toml` run locally: the machine has no WebKitGTK, so no cargo build, check, clippy
or test there (docs/ops/app.md). A fuzz finding's crash artifact
is in the failed run's uploaded artifacts; fix it and add a regression test to
the owning crate's test suite, which CI then runs.
