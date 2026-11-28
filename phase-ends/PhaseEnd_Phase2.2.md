# PhaseEnd — Phase 2.2: Editor analysis in cas-lang (implements Gen 2.2)
Approved: 2026-11-28 | Closed: 2026-11-28 | Planner: claude-opus-5-5/medium | Tasks: 9 done, 0 superseded

## Milestone
Milestone: cas-lang answers an editor's questions about any text, finished or half-typed: byte offsets as lines with UTF-8 and UTF-16 columns, the token and context at a cursor, the names a document defines and uses with their ranges and scopes, fixes for its errors, and each builtin's documentation; unit tests, proptests and a new fuzz target pass on CI and the phase's Language tickets are done (`gh run list --branch master --limit 2`).
Confirmed by the developer at the close.

## Tasks
- T1 — pin the two nDeriv inputs as rows, fix random_n_deriv's near check, set CAS-661 done (I5) | Done: `near` decides values around 1 with the same bound; both 2.1 draws are n_deriv rows; CAS-662 and CAS-661 done; CI and Fuzz green on a9ece66. Summary: The random nDeriv test failed on two correct answers. Both derivatives equal exactly 1 at x = 3/10, and giac's value, read back as an uncertain number around 1, made the "max(1, size)" scale undecidable, so the check said no. The check now tests the same bound as two separate comparisons that can always be decided, and a unit test shows it still rejects values past the tolerance. | commit: a9ece66 | tasks/T1.md | logs/T1.md
- T2 — design page CAS-DOC-60 and the phase's Language tickets | Done: CAS-DOC-60 (Lific, folder Design, pages/109) settles T3-T7's API and rules; Language tickets CAS-663..669 exist. Summary: The design page fixes, before any code, how the editor queries work: how byte offsets become the line and column an editor uses, what the cursor is on, what each name means and where it is defined, which syntax errors get an automatic fix, and how giac's help becomes our builtin documentation with credit. Each later task of this phase has its own ticket. | commit: - | tasks/T2.md | logs/T2.md
- T3 — line index from byte offsets to lines with UTF-8 and UTF-16 columns and back; the lang_analysis fuzz target | Done: `cas_lang::analysis::lines` (`LineIndex`, `Position`, `Encoding`) per CAS-DOC-60 §1/§2 with unit tests and a proptest; fuzz target `lang_analysis` wired into fuzz/Cargo.toml, fuzz.yml (seeded from lang_parse) and fuzz/README.md; CI 46102707696 and Fuzz 46102707764 green on 5c16375f. Summary: Editors count positions as a line and a column, while our parser and queries speak byte offsets. The new line index converts between the two in both counting schemes editors use (UTF-8 bytes and UTF-16 units), with the protocol's line breaks and safe rounding for positions that fall past a line's end or inside a character. A new fuzz target checks those conversions on arbitrary text and is where the next tasks add their own checks. | commit: 5c16375f | tasks/T3.md | logs/T3.md
- T4 — half-typed trees pinned and recovery checked; fixes on lexer and parser errors | Done: half-typed trees pinned alone and with lines below; open lists stop at a statement line; `SyntaxError.fix` per CAS-DOC-60 §5, passed to `Message.fix`, fuzzed in lang_analysis; CI 46109242340 and Fuzz 46109242384 green on f855cced; CAS-665/666 done. Summary: When a user is in the middle of typing, the parser now has tests that fix exactly what tree and errors it gives for unfinished calls, lists, assignments and blocks. An unclosed call or list no longer swallows the complete statements typed on the lines below it. Most lexer and parser errors now carry an automatic fix that an editor can apply as one edit, for example `|x|` to `abs(x)`, `&&` to `and`, a missing `)` or `end` inserted, and `f'(x)` to `diff(f(x), x)`. The session passes these fixes on with its messages, and the fuzzer checks that every fix stays inside the text. | commit: 369317d2 | tasks/T4.md | logs/T4.md
- T5 — cursor query: the token and its context at an offset | Done: `cas_lang::analysis::cursor` (`token_at`, `cursor`, `Cursor`, `CursorKind`, `Call`) per CAS-DOC-60 §1/§3 with per-offset tests on T4's half-typed shapes and fuzz properties; CI 46138318866 and Fuzz 46138318827 green on 3ed77551; CAS-667 done. Summary: An editor can now ask what is under the cursor at any position: which token, whether a name or a type after `::` is being typed (with the span a completion would replace), whether the cursor is in a string, a comment or a number, and which call it is inside and at which argument, even in unfinished input such as `f(x, ` or `sin(`. The fuzzer checks the query at every sampled position of arbitrary text. The fuzz job for it was moved to the faster configuration so it fits its time limit. | commit: 3ed77551 | tasks/T5.md | logs/T5.md
- T6 — symbol index: definitions and uses with ranges, kinds and scopes | Done: `cas_lang::analysis::symbols` indexes every name's definitions, uses, kind and scope on finished and half-typed text, with `at(offset)`; agrees with lowering (differential) and is stable under edits elsewhere (proptest); CI 46153101198 and Fuzz 46153101206 green on c1e3448f; CAS-668 and CAS-670 done. Summary: The editor can now ask, for any piece of text, what each name means: a builtin, a type, a function, a variable, a parameter or a block local, where it is defined and where it is used, and which name sits under the cursor. It works on text that is still being typed. Tests check that it agrees with how the engine itself reads the same program, and that editing one statement never changes what the other statements' names mean. Building that agreement test found a real bug in the engine: in a curried definition such as `f(a)(b) := …` the engine forgot that `a` is a parameter; that is fixed. | commit: - | tasks/T6.md | logs/T6.md
- T7 — documentation table generated from giac's aide_cas, the overlay, lookup by builtin | Done: `cas_lang::analysis::docs` (`docs()`, `Docs::get/iter/hidden_examples`, `Doc`, `Source`, `Departure`) over generated names/en_docs.txt (818 records) and hand-edited names/en_docs_overlay.txt (9 builtins); CI 46159699853 and Fuzz 46159699928 green on 7886a05b; CAS-669 done. Summary: Every builtin now has documentation an editor can show on hover: for 817 builtins and the imaginary unit it is taken from giac's own help file (signature, English summary, related names, examples), with credit to its five authors, and for the 9 builtins giac lacks it is written by hand. Each record also lists the recorded departures from giac that mention it. Examples our parser cannot read are hidden, and their number (135) is pinned by a test so a parser change shows. The fuzzer looks up the documentation of the name at every cursor position. | commit: 7886a05b | tasks/T7.md | logs/T7.md
- T8 — CI and Fuzz green on the pushed head, the phase's tickets done | Done: master code head 27a9261c is pushed; its CI (fmt, clippy, test, fuzz-check, oracle) and Fuzz (57 targets incl. lang_analysis) runs are green; CAS-661..670 are done in Lific. Summary: The phase's final gate passed. The pushed head was tested by every CI job and by the full fuzz run, including the new language-analysis target, and all came back green. Every ticket of the phase is closed in the tracker, and the crate and fuzz READMEs and the card already describe what the phase added. | commit: 27a9261c | tasks/T8.md | logs/T8.md
- T9 — phase cleanup | Done: `.run/2.2/` checked file by file: nothing the project needs is left there; the close may delete it. Summary: The phase's scratch folder held only run logs, copies of the design page, cookbook drafts already banked, and one-off probe and edit scripts whose results are committed. Nothing had to move into the repo. One stray T7 log at the scratch root was moved into the phase folder so the close removes it. | commit: - | tasks/T9.md | logs/T9.md

## Decisions that still bind
- T2 — the analysis API contract lives in CAS-DOC-60 (product doc): one public module `cas_lang::analysis` (lines, cursor, symbols, docs); every query accepts any usize offset (past end → end, inside a char → floor) and returns ranges within the text on char boundaries.
- T2 — `SyntaxError` gains `pub fix: Option<Fix>`, filled in `Parse::finish` (parser.rs:197) from new parser/fix.rs; `Fix` moves from lower.rs:144 to parser.rs, `cas_lang::Fix` unchanged; session.rs:276 copies it.
- T4 — parse errors carry `fix: Option<Fix>` (CAS-DOC-60 §5); a new error kind decides its fix row there.
- T6 — a curried rule's parameters are the pattern variables of every argument list (`f(a)(b)` binds a and b), in lowering and in the index.
-

## Rules proposed
- (none)

## Cookbook entries added
C0126 | Never cargo fmt inside fuzz/: it reformats every target | fuzz,fmt,rustfmt,trap | 2026-11-28 | 2.2/T4 | T4.c1 CAS-666
C0127 | rowan token lookup by offset: covering_element, not linear token_at_offset | rowan,cas-lang,performance,fuzz,offset | 2026-11-28 | 2.2/T5 | T5.c1 6bfb89b2 CAS-667
C0128 | Seeded fuzz targets: libFuzzer's seed pass ignores max_total_time; budget seeds x cost | fuzz,libfuzzer,seed,corpus,timeout,ci | 2026-11-28 | 2.2/T5 | Fuzz 46127546893 lang_analysis
C0129 | cas-lang node ranges can hold trailing trivia: expected ranges from the tree | cas-lang,rowan,syntax,range,test,trivia | 2026-11-28 | 2.2/T6 | T6.c1 CI 46145814818 rule_parameters
C0130 | Workspace clippy pedantic: load checks as assert!, doc names in backticks | clippy,pedantic,lint,doc | 2026-11-28 | 2.2/T7 | T7.c1 CAS-669

## Research
R2.2-001 | phase 2.2 plan: documentation-table sources (aide_cas grammar, aide.py, licence/credit) and LSP query-API context (R0-001, R0-006) | aide_cas line grammar, aide.py entries(), cas-giac departure format, licence, LSP inputs | aide_cas, giac, xcas, GPL-3, licence, credit, aide.py, cas-giac, cas-lang, lsp, position-encoding, semantic-tokens | retriever-digest | 2026-11-28 | 50 lines
R2.2-002 | phase 2.2 `## Interfaces` (line index, cursor query, lexer/parser error fixes, half-typed tests, fuzz every offset). Scope crates/cas-lang only, plus grep of crates/ for item 6. lower.rs, names.rs, session.rs not read. | cas-lang parse/lex surface for phase 2.2 editor queries | cas-lang, parser, lexer, rowan, SyntaxError, recovery, phase-2.2 | retriever-code | 2026-11-28 | 101 lines
R2.2-003 | phase 2.2 plan: interfaces for the lang_analysis fuzz target; carry-over to pin the two nDeriv inputs and fix the near check | lang_* fuzz wiring, proptest layout, and the random_n_deriv flake | fuzz, ci, proptest, derivatives, nDeriv, flaky-oracle | retriever-code | 2026-11-28 | 54 lines
R2.2-004 | phase 2.2 static symbol index in cas-lang (plan `## Interfaces`; separate tree walk vs side table recorded by lowering) | Lowering, names, session and builtins: what a static symbol index would mirror | cas-lang, lowering, scoping, names, session, builtins, phase-2.2 | retriever-code | 2026-11-28 | 109 lines
R2.2-005 | how Max (Symbol::MAX) and Less evaluate with inexact balls touching the other argument; explain failure of `near` in crates/cas-giac/tests/derivatives.rs:37-51 when both sides are exactly 1 | Max/Less on balls near 1, and why oracle `near` fails at exactly 1 | cas-core, ball, comparison, max, less, near, giac-oracle | retriever-code | 2026-11-28 | 49 lines
R2.2-006 | phase 2.2 analysis API design (byte offsets internal, LSP positions at edge); phase next writes LSP server | LSP 3.17 shapes: Position, encodings, semantic tokens, DocumentSymbol, SignatureHelp, PrepareRename | lsp, lsp-3.17, position-encoding, utf-16, semantic-tokens, document-symbol, signature-help, prepare-rename | retriever-web | 2026-11-28 | 71 lines

## Audit
- seed: median 26k, max 26k, n=10 (phase 2.2)
- previous phase 2.1: median 25k, growth 4.9%
- CLAUDE.md: 1109 bytes (-81)
- .claude/skills/pa-external-agents/SKILL.md: 11144 bytes (unchanged)
- .claude/skills/pa-planning/SKILL.md: 8419 bytes (unchanged)
- .claude/skills/project-architect/SKILL.md: 13748 bytes (unchanged)
- .claude-state/memory/MEMORY.md: 53 bytes (unchanged)
- HOW_WE_WORK.md: 8569 bytes
- cookbook/INDEX.md: 23267 bytes
- rules/INDEX.md: 3674 bytes
### Carry audit — phase 2.2 (2026-11-28T02:06:25Z → open UTC, 1 sessions, 861 requests)

| file (read) | chars | n |
|---|---|---|
| parser.rs | 66.5k | 5 |
| GENERATION_PLAN.md | 53.0k | 3 |
| grammar.rs | 45.6k | 11 |
| fuzz.yml | 33.2k | 4 |
| R2.2-004.md | 26.7k | 2 |
| logic.rs | 26.6k | 4 |
| symbols.rs | 24.9k | 2 |
| lexer.rs | 24.6k | 6 |
| lang_analysis.rs | 20.2k | 5 |
| lower.rs | 20.2k | 8 |
| file (write) | chars | n |
|---|---|---|
| doc60.md | 26.4k | 1 |
| symbols.rs | 22.3k | 2 |
| fix.rs | 14.5k | 1 |
| tests.rs | 12.0k | 1 |
| props.rs | 11.8k | 1 |
| cursor.rs | 10.9k | 1 |
| tests.rs | 10.8k | 5 |
| docs.rs | 9.5k | 1 |
| result kind | chars | n |
|---|---|---|
| bash other | 1.1M | 454 |
| Read | 706.0k | 222 |
| Grep | 406.0k | 160 |
| tools/plan_edit.py | 141.4k | 12 |
| run.sh | 29.6k | 49 |
| other | 22.3k | 93 |
| tools/card.py | 18.7k | 5 |
| Glob | 14.2k | 13 |
| Agent | 12.3k | 12 |
| tools/outline.py | 8.6k | 5 |
- spilled: 2 results, 94.4k chars on disk, 0 read whole
- whole reads over 20.0k: 0
- seed floor: retriever-code 5,834 (n 18, prev 5,834) · retriever-digest 5,993 (n 3, prev 5,993) · retriever-web 4,368 (n 4, prev 4,368)
- outline credit: 6 outlines · 0 followed by a ranged read · 0 chars credited
- warm pings: 133 pings over 14 runs, 21 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $2.5613 + relay $0.0000 + re-arm $0.0000 = $2.5613 vs rewrites replaced $10.2110, cheaper than one rewrite: yes, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 480, relay 0, re-arm 33, other 0, relay cost $0.0000
- retriever re-asks: 0 of 3 retriever briefs repeat a lookup of the same run
- noise: 10 lines 486 chars — usage: : 8 lines/362, No such file or directory: 2 lines/124
- price: read $0.20/Mtok · 1h write $7.93/Mtok · output $19.82/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 2875 chars, 861 requests (prev 2436 chars, 947 requests, growth 18.0%)
- candidate: audit_tool_source_prefix (ratified)
- flag: 5 whole-plan reads by pa-expert

## Agent runs
- T3 | pa-claude | partner | claude-opus-5-5 | medium | ctx 177k | $3.939 | saved $25.07 | completed | parent d0fd883b
- T1 | pa-expert | expert | claude-opus-5-5 | medium | ctx 64k | $0.989 | saved $1.54 | completed | parent d0fd883b
- T1 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 43k | $0.013 | saved - | completed | parent ae90a9af
- T2 | pa-expert | expert | claude-opus-5-5 | medium | ctx 162k | $3.329 | saved - | completed | parent d0fd883b
- T2 | retriever-web | retriever | claude-haiku-5-5 | medium | ctx 21k | $0.009 | saved - | completed | parent aef65292
- T3 | pa-expert | expert | claude-opus-5-5 | medium | ctx 72k | $0.886 | saved $1.32 | completed | parent d0fd883b
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 68k | $1.386 | saved - | completed | parent a3bb7d05
- T4 | pa-expert | expert | claude-opus-5-5 | medium | ctx 102k | $1.727 | saved $0.81 | completed | parent d0fd883b
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 144k | $3.814 | saved - | completed | parent ac67ccfe
- T5 | pa-expert | expert | claude-opus-5-5 | medium | ctx 97k | $1.676 | saved $12.55 | completed | parent d0fd883b
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 133k | $4.294 | saved - | completed | parent a0ce08c2
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 43k | $0.679 | saved - | completed | parent a0ce08c2
- T6 | pa-expert | expert | claude-opus-5-5 | medium | ctx 99k | $1.729 | saved $13.61 | completed | parent d0fd883b
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 157k | $4.303 | saved - | completed | parent a81f7e05
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 115k | $2.182 | saved - | completed | parent a81f7e05
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 38k | $0.511 | saved - | completed | parent a81f7e05
- T7 | pa-expert | expert | claude-opus-5-5 | medium | ctx 126k | $2.461 | saved $0.49 | completed | parent d0fd883b
- T7 | pa-coder | coder | claude-opus-5-5 | medium | ctx 89k | $1.913 | saved $0.31 | completed | parent ab4bc175
- T7 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 41k | $0.011 | saved - | completed | parent a80794d8
- T8 | pa-expert | expert | claude-opus-5-5 | medium | ctx 61k | $0.654 | saved - | completed | parent d0fd883b
- T9 | pa-claude | partner | claude-opus-5-5 | medium | ctx 92k | $1.141 | saved - | completed | parent d0fd883b
- T8 | pa-expert | expert | claude-opus-5-5 | medium | ctx 38k | $0.349 | saved - | completed | parent d0fd883b
- T9 | pa-expert | expert | claude-opus-5-5 | medium | ctx 58k | $0.522 | saved - | completed | parent d0fd883b

## Discussions
- (none)

## Deferred
- from T9: the close deletes `.run/2.2/`; no content to rescue. (unconsumed)

## Changes
<!-- appended by plan_edit.py append-change; never hand-edited -->
- 2026-11-28 router: T1 next -> done
- 2026-11-28 router: T2 next -> done
- 2026-11-28 router: T3 next -> done
- 2026-11-28 router: T4 next -> done
- 2026-11-28 router: T5 next -> done
- 2026-11-28 router: T6 next -> done
- 2026-11-28 router: T7 next -> done
- 2026-11-28 router: T8 next -> done
- 2026-11-28 router: T9 next -> done

## Plain-English Recap
Phase 2.2, Editor analysis in cas-lang, closed on the developer's yes. Final gate on 27a9261c: CI 46164620101 green (5 jobs), Fuzz 46164620028 green (57 jobs). CAS-661 to CAS-670 done. Built under cas_lang::analysis to CAS-DOC-60 (still a Lific draft), each with tests: lines (byte offsets to and from line and column, UTF-8 and UTF-16 columns, clamping, T3); half-typed recovery, where an unclosed call or list ends at a line break followed by `name :=` or a statement keyword, plus SyntaxError.fix from parser/fix.rs (the `'` fix only for f'(x) and f''(x), T4); cursor (name being typed, string, comment or number, innermost unclosed call and which argument, T5); symbols (kinds, definitions and uses, scopes, stable across edits in other statements, T6, which also fixed curried-rule parameters in lowering under CAS-670); docs (scripts/doc_table.py builds en_docs.txt, 818 records from xcas 2.0.0.21's aide_cas with GPL-3+ credit, plus en_docs_overlay.txt for 9 builtins, T7). New fuzz target lang_analysis, without ASan. T1 fixed random_n_deriv's near check (it now always decides when giac's answer is a ball around 1) and pinned the two inputs (CAS-662). Cookbook C0125 to C0130. Open: the lang_analysis seed pass takes about 48 of the job's 51 minutes, which leaves almost no fuzzing (2.3 planning); whether hover shows the noisy dep: lines that quote giac's answers (2.3); f(g(x, with lines below is not recovered (needs a Pratt-loop change); CAS-DOC-57 to 60 are drafts; the giac 2.1 move is the developer's call before 2.6; Integrate's DiracDelta and piecewise paths go to 2.6; the note-only commits are unpushed.
