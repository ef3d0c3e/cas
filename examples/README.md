# Example corpus

Every `.cas` file here is a byte copy of a file the project already tests elsewhere, kept in one place so
that each runs end to end through the language server (CAS-766). The copies are not edited by hand: change
the source, then copy it here again (`cp <source> examples/`).

| File | Source |
| --- | --- |
| `assume.cas`, `balls.cas`, `basics.cas`, `decimals.cas`, `derivatives.cas`, `digits.cas`, `errors.cas`, `guards.cas`, `numeric.cas`, `polynomials.cas`, `procedure_errors.cas`, `procedures.cas` (the Collatz procedure), `redefinition.cas`, `up_rules.cas` | `crates/cas-lang/tests/sessions/` (scripted sessions, transcripts in the `.out` beside them) |
| `gallery.cas`, `graphs2d.cas`, `regions.cas`, `resample.cas`, `surface.cas` | `app/e2e/` (the desktop app's WebdriverIO inputs) |
| `fixture.cas` | `editors/nvim/` (the headless Neovim check's fixture) |

## `expected.txt`

One line per file:

```
<file> <source path> [<line>:<status> ...]
```

`<file>` is the name here, `<source path>` the original's path from the repository root. Each `<line>:<status>`
gives the 0-based line a statement starts on and the `cas/run` status it must have (`ran`, `skipped`,
`interrupted`, `notRun`); a statement not listed must be `ran`. A statement is `skipped` when it does not
parse or lower (a syntax error, `sin x`, a definition in a block): evaluation errors still count as `ran`.

## How CI checks it

CI's `neovim` job runs `editors/nvim/check.lua <cas-lsp> editors/nvim/fixture.cas examples`; its check 11
(corpus), for every line of `expected.txt`:

- the copy's bytes equal its source's, and every `examples/*.cas` has a line (and every line a file);
- the file, opened in Neovim, gets its `textDocument/publishDiagnostics`;
- `cas/run` answers with the listed statuses and no `stopped`;
- `cas/symbols` answers with a list of definitions, each with a name and a range.

Status differences are collected over all files and reported in one failure, each file's non-`ran`
statements beside its expected list. Every wait is bounded at 120 s (the debug build), and ends early,
failing, if the server exits.
