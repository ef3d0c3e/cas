# PhaseEnd — Phase 2.3: Language server I: editing (implements Gen 2.3)
Approved: 2026-11-28 | Closed: 2026-11-29 | Planner: claude-opus-5-5/max | Tasks: 11 done, 0 superseded

## Milestone
Milestone: `cas-lsp` serves completion, hover, signature help, diagnostics with quick fixes, semantic tokens, document symbols, go to definition, references and rename over stdio, and a TextMate grammar and a thin VS Code client bring it to VS Code; its in-process protocol tests, a stdio test of the built binary, the grammar tests and a new fuzz target pass on CI, the lang_analysis fuzz job's seed pass takes minutes instead of about 48, and the phase's Language server and Language tickets are done, save the one it files as backlog (`gh run list --branch master --limit 2`).
Confirmed by the developer at the close.

## Tasks
- T1 — Lific module Language server, its design page and the phase's tickets | Done: Lific has the module Language server (id 106), named in the card's module list. Its design page CAS-DOC-61 (folder Design, draft) settles T2-T9. Tickets CAS-671..686 cover each change, and CAS-687 is the Language backlog ticket for `f(g(x, `. Summary: The phase now has its design. The language server is a small synchronous crate on rust-analyzer's lsp-server and lsp-types, a core with no I/O behind a thin stdio loop. The page fixes how each cas-lang query becomes a protocol answer, how the server and its fuzz target are tested, how the slow fuzz seed pass is cut, and how the VS Code grammar and client are laid out. Every later task has a ticket to commit under. | commit: - | tasks/T1.md | logs/T1.md
- T2 — documentation table back to CAS-DOC-60 §6's departure rule: a candidate list and hand-written notes | Done: en_docs.txt has no `dep:` line and the loader rejects one; `doc_table.py departures` lists the 77 departure items with their README lines and targets; 26 targets carry an overlay note "Departs from giac: …" naming inputs only, and a test checks the prefix. Summary: The documentation table used to copy whole departure paragraphs from the oracle README into every record they touched, giac's answers included, so the hover would have shown noise. Those lines are gone. A command now lists the candidate departures, and each one was judged by hand: only a departure that contradicts what the record's summary, signature or a kept example shows got a short note, which names the inputs and never giac's answer. | commit: 60700cba | tasks/T2.md | logs/T2.md
- T3 — crates/cas-lsp: the message loop, documents, diagnostics and quick fixes, in-process and stdio tests | Done: crates/cas-lsp (lib + `cas-lsp` bin) answers initialize, keeps full-sync documents, pushes diagnostics and answers quick fixes; in-process golden tests and one stdio test green on CI 46199653831, Fuzz 46199653832 completed green on 1dfab4f6; CAS-672 done. Summary: The language server now exists as a crate. It negotiates the position encoding, tracks open documents, reports parse and lowering errors as diagnostics and offers each available fix as a quick fix. Tests drive the core in-process with hand-written expected answers and run the real binary over stdio with a timeout, and both pass on CI. | commit: - | tasks/T3.md | logs/T3.md
- T4 — the server fuzz target, and the lang_analysis seed pass cut to minutes | Done: new libFuzzer target `lsp` drives `cas_lsp::Server` per CAS-DOC-61 §12; seeded targets merge their seed once under `corpus-<t>-m1-` then fuzz their own corpus alone; lang_analysis CAP 256; checkout v7 everywhere. CI 46204432637 green, Fuzz 46204432632 (merge run) and 46209816310 (post-merge dispatch) green on 45ddc6fb; CAS-673/674/675 done. Summary: The language server now has its own fuzz target, which opens random text, edits it, asks for quick fixes anywhere (including past the end) in both position encodings, and checks every answer lies in the document and every fix applies. The slow start of the seeded language targets is gone: they take in lang_parse's corpus once, keeping only the inputs that add coverage, and afterwards start fuzzing within about a minute instead of the 48 minutes lang_analysis needed before. All workflows use the current actions/checkout. | commit: - | tasks/T4.md | logs/T4.md
- T5 — semantic tokens, full and range | Done: cas-lsp advertises the §5 legend and answers semanticTokens/full and /range; `SymbolKind::is_value` in cas-lang. CI 46214648108 and Fuzz 46214647981 (58 jobs) green on 41db2f14; CAS-676, CAS-677 done. Summary: Editors can now colour cas code by meaning, not just by shape. Names take their colour from what they refer to: a builtin command, a constant, a user function, a variable, a parameter, a local or a type. Everything else is coloured as a keyword, number, string, comment or operator. Strings and comments that run over several lines are cut into one piece per line. Tests compare the server's answers with hand-written expectations, and the fuzzer checks that every answer is well ordered and lies inside its lines. | commit: - | tasks/T5.md | logs/T5.md
- T6 — completion and signature help | Done: cas-lsp answers textDocument/completion, completionItem/resolve and textDocument/signatureHelp per CAS-DOC-61 §6/§7; cas-lang has `cursor::KEYWORDS` and `Symbols::rules`. CI 46219580862 and Fuzz 46219580865 (58 jobs) green on 68954bc3; CAS-678..681 done. Summary: The editor now suggests names while you type: commands and their aliases, keywords, and the document's own names in scope, with type names after `::` and nothing inside strings, comments or numbers. Inside a call it shows the command's signature from the help table, or a user function's parameters from its rules, and highlights the argument being typed. The language library gained the small queries this needs, so the server still walks no syntax tree itself. Golden tests and the server fuzz target cover both features. | commit: - | tasks/T6.md | logs/T6.md
- T7 — hover over builtins and user names | Done: cas-lsp answers textDocument/hover per CAS-DOC-61 §8 (records with signature, alias line, summary, examples, see also, notes, credit; user names with kind and definition text; types, syntax forms, planned names); golden suite and fuzz property green. CI 46224643433 and Fuzz 46224643442 (58 jobs) green on 7e103818; CAS-682 done. Summary: Hovering a name in the editor now shows its help: a command's signature, what it does, example inputs, related names, our notes where we differ from giac, and the credit to giac's help when the text comes from there. A name the user defined shows what kind it is and the text of its definitions. Keywords, numbers, strings and empty spots show nothing. Golden tests and the server fuzz target cover it. | commit: - | tasks/T7.md | logs/T7.md
- T8 — document symbols, go to definition, references and rename | Done: cas-lsp answers documentSymbol, definition, references, prepareRename and rename per CAS-DOC-61 §9; golden tests and fuzz properties green on CI 46229141732 and Fuzz 46229141716 (completed success) on 66e8d227; CAS-683 done. Summary: The language server now gives an outline of a document's definitions, jumps to a name's definitions, lists its uses, and renames a user name safely. Renaming refuses names of the language, keywords, text that is no name, and any new name that would make some other name refer to something else; that check reindexes the renamed text instead of reasoning about scopes. Tests check hand-written answers, and the fuzzer sends all four requests at random positions with random new names. Everything passes on CI. | commit: - | tasks/T8.md | logs/T8.md
- T9 — TextMate grammar and thin VS Code client, with their CI job | Done: editors/vscode/ (package cas-vscode) holds the source.cas TextMate grammar, 7 grammar test files (162 assertions) and a thin vscode-languageclient extension for `.cas`; CI job `editors` green on 58785b9f (CI 46233820735), Fuzz 46233820724 completed; CAS-684..686 done. Summary: The language now has syntax colouring in VS Code through a TextMate grammar that follows the lexer, and a small extension that starts the language server for `.cas` files. The grammar is tested on CI with one assertion for every rule and for the lexer's tricky cases, and all passed on the first CI run. The server's README now explains how to set it up in VS Code, Neovim and Helix, and why Zed must wait for a tree-sitter grammar. | commit: - | tasks/T9.md | logs/T9.md
- T10 — CI and Fuzz green on the pushed head, the phase's tickets done | Done: master bb488e92 pushed; CI 46237631587 (fmt, clippy, test, oracle, fuzz-check, editors) and Fuzz 46237631646 (58 jobs, lsp and lang_analysis included) completed success. CAS-671..686 done in Lific; CAS-687 stays backlog. README.md names cas-lsp's capabilities, editors/vscode and the editors job. Summary: The phase's work now passes every check on GitHub on the last pushed commit: formatting, lints, the tests, the giac oracle tests, the editor extension's checks and all 58 fuzz targets, the language server's own included. Every ticket the phase opened is closed except the planned backlog one for half-typed nested calls. The top-level README was the one doc still describing the server as diagnostics only; it now lists what the server does and points to the VS Code extension. | commit: bb488e92 | tasks/T10.md | logs/T10.md
- T11 — phase cleanup | Done: .run/2.3/ checked file by file; nothing the project still needs lives only there; the close may delete it. Summary: The phase's scratch folder was checked against the repo and the tracker. Its cookbook drafts are all banked, its design-page drafts match or predate the pages in Lific, and its fuzz and CI logs hold no finding that is not already a ticket or a fixed test. Nothing had to move. | commit: - | tasks/T11.md | logs/T11.md

## Decisions that still bind
- T1 — CAS-DOC-61 is the contract for T2-T9; a task that must depart from it records the departure under Deviations and edits the page's section in the same task.
- T2 — a departure reaches the docs only as an overlay `note:` starting "Departs from giac: " that names inputs, never giac's answers (CAS-DOC-60 §6); hover (T7) shows notes, nothing else of the departures.
-

## Rules proposed
- T4 — none
- T5 — coders never `git stash` (or any whole-tree git op) while the tree holds uncommitted files outside their brief.
- T6 — none
- T7 — none
- T8 — the coder agent's push rule should yield to R16, or expert briefs should say the expert pushes.

## Cookbook entries added
C0131 | Vetting a new crate pin: scratch crate under resolver 3 and the MSRV, licences from the registry | cargo,dependency,msrv,resolver,licence,pin | 2026-11-28 | 2.3/T1 | 2.3/T1 lsp-server/lsp-types probe
C0132 | fn returning a must_use type: give #[must_use] a reason (local vs CI clippy) | clippy,pedantic,must_use,lint,ci | 2026-11-29 | 2.3/T3 | CI 46198879533 clippy
C0133 | Seeded fuzz target: merge seed once under a tagged cache key; actions/cache is versioned by path | fuzz,libfuzzer,seed,corpus,merge,actions-cache,ci | 2026-11-29 | 2.3/T4 | T4.c1 7bfae337
C0134 | Semantic tokens: per-line split via LineIndex, range as filtered full, cycled fuzz sweep | lsp,semantic-tokens,lineindex,fuzz,cas-lsp | 2026-11-29 | 2.3/T5 | T5.c1 092d388f CAS-676
C0135 | clippy single_range_in_vec_init: test helpers take (start, end) tuples | clippy,tests,ranges | 2026-11-29 | 2.3/T6 | T6.c1
C0136 | SymbolInfo.name is the canonical spelling: alias tests read the written text | cas-lang,symbols,alias,names,lsp,hover | 2026-11-29 | 2.3/T7 | CI 46223841401 hover golden
C0137 | lsp-types untagged responses: [] parses as the first array variant | lsp,lsp-types,serde,untagged,fuzz | 2026-11-29 | 2.3/T8 | T8.c1 CAS-683
C0138 | textmate-grammar-test files written blind: v1 header, <~- for cols 0-1, column check script | textmate,grammar,vscode,ci-only | 2026-11-29 | 2.3/T9 | T9.c1 21442b06

## Research
R2.3-001 | phase 2.3 plan input. (A) how `dep:` lines are made, loaded, used, and what CAS-DOC-60 §6 departure rule needs. (B) where the parser change for a half-typed `f(g(x, ` swallowing the lines below goes. Locate only. | Doc table `dep:` lines, overlay `note:`, and the `f(g(x, ` parse | doc-table, en_docs, overlay, departures, dep, note, parser, pratt, half-typed, CAS-665, CAS-DOC-60, CAS-669 | retriever-code | 2026-11-28 | 87 lines
R2.3-002 | phase 2.3 plan, `## Interfaces` section (cas-lsp as a thin translator over cas-lang 2.2 analysis, CAS-DOC-60) | cas-lang public API for the cas-lsp crate (signatures, record shapes, file:line) | cas-lang, analysis, lsp, api, signatures | retriever-code | 2026-11-28 | 160 lines
R2.3-003 | phase 2.3 plan (crates/cas-lsp + thin binary, server fuzz target, node CI job, lang_analysis seed-pass fix) | Workspace, CI and fuzz layout for the phase 2.3 plan (partial, tool budget reached) | ci, fuzz, cargo, workspace, lang_analysis, seed-corpus | retriever-code | 2026-11-28 | 100 lines
R2.3-004 | phase 2.3 plan, design notes, risks and per-task research citations (LSP editing server over cas-lang) | Phase 2.3 (LSP I: editing) needs from the gen-2 research reports | lsp, lsp-types, lsp-server, tower-lsp-server, async-lsp, lsp-3.17, position-encoding, semantic-tokens, document-symbol, signature-help, prepare-rename, textmate, vscode, neovim, zed, helix, ci, fuzz, cas-lang, gaps | retriever-digest | 2026-11-28 | 53 lines
R2.3-005 | phase 2.3 design page, dependency facts and editor config snippets | LSP dependency and editor-config facts for phase 2.3 (as of 2026-11-28) | lsp, rust, crates, npm, vscode, github-actions, zed, neovim | retriever-web | 2026-11-28 | 80 lines
R2.3-006 | phase 2.3 design page for the language server (semantic tokens, TextMate grammar, completion detail, diagnostics codes) | cas-lang lexer, lowering errors, names, symbols, and .cas inventory for the phase 2.3 language-server design | cas-lang, lexer, textmate, diagnostics, names, symbols, cas-files | retriever-code | 2026-11-28 | 105 lines
R2.3-007 | phase 2.3 design page (cas-lsp) dependency facts | lsp-server 0.10.0 / lsp-types 0.97.0 API, gating, deps and licences | lsp, rust, lsp-server, lsp-types, licences, dependencies | retriever-web | 2026-11-28 | 77 lines

## Audit
- seed: median 26k, max 27k, n=11 (phase 2.3)
- previous phase 2.2: median 26k, growth 0.6%
- CLAUDE.md: 1109 bytes (-81)
- .claude/skills/pa-external-agents/SKILL.md: 11144 bytes (unchanged)
- .claude/skills/pa-planning/SKILL.md: 8419 bytes (unchanged)
- .claude/skills/project-architect/SKILL.md: 13748 bytes (unchanged)
- .claude-state/memory/MEMORY.md: 53 bytes (unchanged)
- HOW_WE_WORK.md: 9126 bytes
- cookbook/INDEX.md: 24657 bytes
- rules/INDEX.md: 3674 bytes
### Carry audit — phase 2.3 (2026-11-28T20:57:34Z → open UTC, 1 sessions, 792 requests)

| file (read) | chars | n |
|---|---|---|
| lsp.rs | 73.2k | 5 |
| doc61.md | 57.0k | 8 |
| doc60.md | 55.1k | 4 |
| GENERATION_PLAN.md | 53.0k | 3 |
| parser.rs | 48.0k | 6 |
| grammar.rs | 45.7k | 15 |
| lexer.rs | 38.3k | 8 |
| fuzz.yml | 36.4k | 8 |
| docs.rs | 31.0k | 4 |
| symbols.rs | 30.0k | 8 |
| file (write) | chars | n |
|---|---|---|
| page.md | 38.4k | 1 |
| lsp.rs | 16.9k | 2 |
| protocol.rs | 14.8k | 2 |
| completion.rs | 13.4k | 1 |
| navigation.rs | 11.6k | 1 |
| retriever-code-cas-lang-lexer-lower-names.md | 9.9k | 1 |
| server.rs | 8.6k | 1 |
| semantic_tokens.rs | 8.6k | 1 |
| result kind | chars | n |
|---|---|---|
| bash other | 1.4M | 526 |
| Read | 1.2M | 292 |
| Grep | 428.1k | 190 |
| tools/plan_edit.py | 224.2k | 16 |
| run.sh | 36.3k | 62 |
| Glob | 27.6k | 21 |
| other | 24.5k | 87 |
| tools/card.py | 22.9k | 3 |
| Agent | 12.4k | 12 |
| tools/outline.py | 10.4k | 8 |
- whole reads over 20.0k: 0
- seed floor: retriever-code 5,869 (n 22, prev 5,869) · retriever-digest 6,052 (n 4, prev 6,052) · retriever-web 4,401 (n 6, prev 4,401)
- outline credit: 6 outlines · 3 followed by a ranged read · 38.1k chars credited
- warm pings: 9 pings over 5 runs, 5 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $0.2407 + relay $0.0000 + re-arm $0.0000 = $0.2407 vs rewrites replaced $4.1892, cheaper than one rewrite: yes, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 432, relay 0, re-arm 23, other 0, relay cost $0.0000
- retriever re-asks: 0 of 2 retriever briefs repeat a lookup of the same run
- noise: 10 lines 538 chars — usage: : 8 lines/374, No such file or directory: 2 lines/164
- price: read $0.20/Mtok · 1h write $7.94/Mtok · output $19.84/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 4199 chars, 792 requests (prev 4519 chars, 861 requests, growth -7.1%)
- candidate: audit_tool_source_prefix (ratified)
- flag: 2 whole-plan reads by pa-expert

## Agent runs
- T4 | pa-claude | partner | claude-opus-5-5 | medium | ctx 131k | $1.918 | saved $14.76 | completed | parent d0fd883b
- T1 | pa-expert | expert | claude-opus-5-5 | medium | ctx 186k | $4.102 | saved $1.10 | completed | parent d0fd883b
- T1 | retriever-web | retriever | claude-haiku-5-5 | medium | ctx 32k | $0.015 | saved - | completed | parent a7c08a99
- T1 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 50k | $0.018 | saved - | completed | parent a7c08a99
- T2 | pa-expert | expert | claude-opus-5-5 | medium | ctx 150k | $2.767 | saved $0.97 | completed | parent d0fd883b
- T2 | pa-coder | coder | claude-opus-5-5 | medium | ctx 41k | $0.404 | saved - | completed | parent ab0be069
- T3 | pa-expert | expert | claude-opus-5-5 | medium | ctx 76k | $1.226 | saved $2.61 | completed | parent d0fd883b
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 139k | $2.948 | saved - | completed | parent a577f749
- T4 | pa-expert | expert | claude-opus-5-5 | medium | ctx 90k | $1.571 | saved - | completed | parent d0fd883b
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 93k | $1.723 | saved - | completed | parent a9ac1049
- T5 | pa-expert | expert | claude-opus-5-5 | medium | ctx 80k | $1.321 | saved $9.52 | completed | parent d0fd883b
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 122k | $2.357 | saved - | completed | parent a5d6f5a4
- T6 | pa-expert | expert | claude-opus-5-5 | medium | ctx 88k | $1.397 | saved $12.49 | completed | parent d0fd883b
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 79k | $1.250 | saved - | completed | parent a9c180b1
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 162k | $3.792 | saved $0.09 | completed | parent a9c180b1
- T7 | pa-expert | expert | claude-opus-5-5 | medium | ctx 94k | $1.728 | saved $2.98 | completed | parent d0fd883b
- T7 | pa-coder | coder | claude-opus-5-5 | medium | ctx 102k | $1.870 | saved - | completed | parent a1ad3d9b
- T8 | pa-expert | expert | claude-opus-5-5 | medium | ctx 85k | $1.315 | saved $2.15 | completed | parent d0fd883b
- T8 | pa-coder | coder | claude-opus-5-5 | medium | ctx 146k | $3.059 | saved - | completed | parent a7eff059
- T9 | pa-expert | expert | claude-opus-5-5 | medium | ctx 70k | $0.987 | saved $0.35 | completed | parent d0fd883b
- T9 | pa-coder | coder | claude-opus-5-5 | medium | ctx 91k | $1.529 | saved - | completed | parent ac60bc33
- T10 | pa-expert | expert | claude-opus-5-5 | medium | ctx 63k | $0.730 | saved - | completed | parent d0fd883b
- T11 | pa-expert | expert | claude-opus-5-5 | medium | ctx 47k | $0.439 | saved - | completed | parent d0fd883b
- T11 | pa-claude | partner | claude-opus-5-5 | medium | ctx 75k | $0.648 | saved - | completed | parent d0fd883b

## Discussions
- (none)

## Deferred
- from T11: the close deletes .run/2.3/. (unconsumed)

## Changes
<!-- appended by plan_edit.py append-change; never hand-edited -->
- 2026-11-28 router: T1 next -> done
- 2026-11-28 router: T2 next -> done
- 2026-11-29 router: T3 next -> done
- 2026-11-29 router: T4 next -> done
- 2026-11-29 router: T5 next -> done
- 2026-11-29 router: T6 next -> done
- 2026-11-29 router: T7 next -> done
- 2026-11-29 router: T8 next -> done
- 2026-11-29 router: T9 next -> done
- 2026-11-29 router: T10 next -> done
- 2026-11-29 router: T11 next -> done

## Plain-English Recap
Phase 2.3, Language server I: editing, closed on the developer's yes. Final gate on bb488e92: CI 46237631587 green (fmt, clippy, test, oracle, fuzz-check, editors), Fuzz 46237631646 green (58 jobs). CAS-671 to CAS-686 done; CAS-687 (f(g(x, swallowing lines) stays backlog. Built: Lific module Language server (id 106), design page CAS-DOC-61 (still a draft, T1). crates/cas-lsp: library with an I/O-free Server::handle core and a stdio binary, lsp-server 0.10.0, lsp-types 0.97.0, serde_json 1.0.154; UTF-8 position encoding when offered, else UTF-16; full document sync, diagnostics and quick-fix codeActions (T3); semantic tokens full and range, SymbolKind::is_value in cas-lang (T5); completion with resolve and signature help, cursor::KEYWORDS and Symbols::rules in cas-lang (T6); hover over builtins and user names, never giac answers, overlay departure notes shown (T7); document symbols, definition, references, rename that refuses capture by re-indexing the renamed text (T8). editors/vscode: package cas-vscode with TextMate grammar source.cas (162 assertions in 7 test files), a thin vscode-languageclient client, and the CI job editors (node 24, npm ci, tsc, grammar tests); setup for Neovim 0.11+ and Helix in crates/cas-lsp/README.md, Zed left out (T9). Fuzz: new target lsp covering every request; seeded targets merge their seeds once with -merge=1 under cache key corpus-<t>-m1-, then fuzz their own corpus; lang_analysis CAP 1024 to 256, INITED in about 74 s instead of about 2880 s; actions/checkout v4 to v7 (T4). Docs table: doc_table.py writes no dep: lines, the loader rejects them, 26 hand-written "Departs from giac:" overlay notes naming inputs only, a doc_table.py departures subcommand (T2). Cookbook C0131 to C0138. Open, for 2.4 planning: seed-dependent reds CAS-688 (symbols proptest stable_under_an_edit_elsewhere) and CAS-689 (random_is_irreducible on (x*y-2)^2, giac wrong); lang_session never fuzzes (INITED at 792 s, longer than FUZZ_TIME 600 s, no ticket); rule candidates: coders never git stash while the tree holds files outside their brief (T5), and the coder never-push rule against R16 (T8); 3 moderate npm audit advisories left alone; CAS-DOC-57 to 61 are drafts; the giac 2.1 move is the developer's call before 2.6; Integrate's DiracDelta and piecewise paths go to 2.6; the note-only commits after bb488e92 are unpushed.
