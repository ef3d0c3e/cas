# PhaseEnd — Phase 2.5: Desktop app I: editor, results and symbols (implements Gen 2.5)
Approved: 2026-11-30 | Closed: 2026-12-01 | Planner: claude-opus-5-5/xhigh | Tasks: 13 done, 2 superseded

## Milestone
Milestone: The desktop app opens and saves a document, edits it with the server's completion, hover, signature help, diagnostics and semantic colouring, runs it with a stop button, shows each result as rendered math, and lists the defined symbols in their own view; its CI job (unit tests and WebDriver end-to-end tests under a virtual display) passes, the developer has reviewed its screenshots, and the Desktop app tickets are done (`gh run list --branch master --limit 2`).
Confirmed by the developer at the close.

## Tasks
- T1 — Desktop app module, its design page and the phase's tickets | Done: Lific module Desktop app (id 107) exists and the card lists it; design page CAS-DOC-62 settles the ten points for T3-T9; tickets CAS-704..708 filed; CAS-702 has its resolution line. Summary: The desktop app now has its contract. The page fixes where the app's files live, how its Rust side starts the language server and passes its messages to the page, what each button sends to the server and when, how results are drawn as math and marked out of date after an edit, how open and save work and are tested without the native file dialog, the three test layers with one end-to-end scenario per feature, the new CI job, and every new dependency with its licence and pinned version. Each later task has one ticket. | commit: - | tasks/T1.md | logs/T1.md
- T2 — random_normal can't turn CI red: its drawn input pinned, its class skipped, a ticket filed | Done: random_normal's failing draw is a departures() row and a proptest seed, its class is skipped exactly, CAS-709 records it as a departure to keep; CI 46386052349 green. Summary: The random normal sweep failed once because giac wrote a result over a constant denominator as a fraction, (1-x)/3, where ours writes 1/3 - x/3. Probing giac showed that it usually writes such results our way too and keeps the fraction only on one evaluation path, so ours is kept as a deliberate difference. The failing input is now a pinned row, and the sweep skips the small class of draws where it can happen. | commit: 2322669f | tasks/T2.md | logs/T2.md
- T3 — the app's shell and its CI job | Done: app/ holds the Tauri 2 shell (own workspace, lockfiles, unsafe denied) that starts cas-lsp, frames LSP over stdio and relays it through IPC; CI job `app` runs units, vitest and a WebDriver scenario under xvfb, green twice (46395155009, 46397549541); Fuzz 46397549476 green on the head; CAS-704 done. Summary: The desktop app now exists as a shell: a window whose page starts the language server, asks it to initialize and shows its name and version, proving messages travel both ways. A new CI job builds and tests it on Ubuntu 24.04, including a real browser-driver test whose screenshot is kept for review. The docs and the card now explain where the app lives and what may run locally. | commit: c145b031 | tasks/T3.md | logs/T3.md
- T4 — editor spike: CodeMirror 6 or Monaco against cas-lsp, settled on CI | Done: the app's editor is CodeMirror 6 with @codemirror/lsp-client 6.3.1 over IpcTransport; scenario `editor` green on CI 46406213501 (screenshot in app-e2e); CAS-DOC-62 §11 records the choice with evidence; CAS-705 done on its own jobs (Fuzz 46406213471 red only in poly_integrate, not T4's; R199's way). Summary: The app now has a real editor connected to the language server. A test on CI types the sample document and checks that the server's suggestions, hover help, the error mark, colouring by kind of word and a computed answer all appear on the page. CodeMirror was chosen over Monaco because its client fits our message bridge unchanged and lacks only colouring, which took about 150 lines of ours, while Monaco would add some thirty packages and a far larger page. The reasons and the numbers are written into the app's design page. | commit: 34682208 | tasks/T4.md | logs/T4.md
- T5 — the editor in full: open and save, completion, hover, signature help, diagnostics, semantic colouring | Done: Open and Save work through files.rs/files.ts and the CAS_APP_PICK_PATH hook; scenarios 3-8 of CAS-DOC-62 §8 green on CI 46415851952 (8/8 specs) and Fuzz 46415852000 green (58/58) on 09aa45e6; CAS-706 done. Summary: The app can now open a .cas file into the editor and save the editor's text back to disk, and each editor feature has its own end-to-end test on CI: suggestions, hover help, the signature tip inside a call, the error mark with its message, and colouring by kind of word. The tests go round the native file dialog by a test-only path setting, as the design page says. On Linux the real file dialog goes through the desktop's portal service, because the dialog library's usual GTK build cannot sit beside the GTK version Tauri uses. | commit: 09aa45e6 | tasks/T5.md | logs/T5.md
- T6 — the results pane: Run and Stop, each result as rendered math, messages linked to their ranges | Done: results.ts draws every cas/run statement (MathML, KaTeX where WebKitGTK fails, input fallback, statuses, messages, (cut)), Run/Stop/Reset wired, stale rule of §5; scenarios run, stop, gallery, stale green on CI 46440247147 (app job, 12/12 specs, 8/8 jobs); Fuzz 46440247022 green; CAS-707 done. Summary: The app now shows the answers of a run beside the editor. Each statement appears as typeset math, with its status and its error or warning messages, and clicking a result or a message selects its text in the editor, unless the text has changed since the run, in which case the pane is marked out of date and clicks do nothing. Stop halts a long computation, and the next run works. A gallery of typical results showed that the system web view draws most of our math correctly but loses brackets and some subscripts, so those statements, and only those, are drawn with KaTeX from the LaTeX the server also sends. | commit: 2fcabbfd | tasks/T6.md | logs/T6.md
- T7 — the symbols view: cas/symbols as a table, a click goes to the definition | Done: `#symbols` under `#results` lists cas/symbols' definitions (name, kind, text) in the server's order after every run and reset answer; clicks select the range unless null or stale; scenario 13 green on CI 46452796013 (13/13 specs, 8/8 jobs), Fuzz 46452796180 green (58 jobs); CAS-708 done. Summary: The app now shows what the session knows. Below the results there is a table of every definition the last run made (its name, whether it is a value, a rule or an assumption, and its text), and clicking one selects where it was written in the editor. Once the text is edited the table is marked out of date and clicks no longer move the cursor, the same way the results pane behaves. | commit: 457e2795 | tasks/T7.md | logs/T7.md
- T8 — CI and Fuzz green on the pushed head, the phase's tickets done | Done: master f35e4b10 pushed; CI 46463808522 green (8/8 jobs, app included) and Fuzz 46463808172 green (58/58); CAS-704..708 and CAS-709 done; the phase's docs, card and CAS-DOC-62 match what was built. Summary: The phase's last pushed commit passes every CI job, including the desktop app's own job, and the full fuzzing run. All five desktop app tickets and the random_normal ticket are closed. Some documentation had fallen behind small things the later tasks changed (the symbols unit tests, two pinned packages, the WebKit build CI installs, how the app's lockfile is updated, why the job's time limit stays at 45 minutes), and those lines were brought up to date. The language-session fuzzer's start-up check took about 518 seconds this run, well over the 300 seconds the plan watches for, so the corpus re-merge is now the developer's decision. | commit: f35e4b10 | tasks/T8.md | logs/T8.md
- T9 — the developer reviews the app's screenshots | Done: the 13 e2e screenshots of CI 46463808522 (app job, head f35e4b10) are in .run/2.5/screenshots/ with one line each below; waiting on the developer's remarks. Summary: The desktop app's end-to-end tests save a picture of the window at the end of each of their 13 scenarios. They have been downloaded from the last green CI run, and each is described below so the developer can decide which remarks to fix in this phase and which to file for 2.8. Nothing was changed yet. A few things stand out: some screenshots show the editor without colours, results are centred, one gallery line runs off the pane, and a definition line shows an empty result. | commit: - | tasks/T9.md | logs/T9.md
- T10 — phase cleanup | Done: `.run/2.5/` checked group by group; everything the project needs from it is already in Lific, the cookbook, the repo or CI artifacts, so the close can delete it. Summary: The phase scratch folder was checked against where each kind of content belongs. The design page in Lific matches the newest local draft exactly, every cookbook draft was banked, the giac probe inputs are quoted in their ticket and the oracle README, the tickets are done in Lific, and the screenshots live on as CI artifacts. Nothing had to be moved. | commit: - | tasks/T10.md | logs/T10.md
- T11 — poly_integrate fuzz timeout: fix the latent cas-poly slowdown under a new ticket | Done: CAS-710 done; `quadratic::pair` finds S by subresultants on cleared denominators; CI 46508016319 and Fuzz 46508016397 green on e43e974e. Summary: The fuzzer timed out integrating a rational function because one gcd, taken over a quadratic number field, used the plain Euclidean algorithm and its fractions grew huge. That gcd now runs fraction-free and gives the same answer five times faster on the failing input, with a regression test and the algorithm chapter updated. CI and the full fuzz run are green on the pushed head. | commit: e43e974e | tasks/T11.md | logs/T11.md
- T14 — T9 review fixes: colouring in shots, left-aligned and wrapped results; 2.8 tickets for the rest | Done: Every e2e screenshot waits for fresh semantic tokens; results start at the pane's left edge and wide results wrap; CI 46519980424 green on 616e2b78; CAS-711..713 done; 2.8 backlog CAS-714..718 filed. Summary: The missing colours in three screenshots were a timing artefact: the app recolours 300 ms after the last edit, and the scenarios shot inside that window. The app now marks when its colours match the text and every screenshot waits for that mark. Results are no longer centred, and a result too wide for the pane is redrawn so it wraps onto several lines instead of scrolling sideways. The other review findings are tickets for 2.8. | commit: 616e2b78 | tasks/T14.md | logs/T14.md
- T15 — final gate again: CI and Fuzz green after the review fixes and T11, lang_session re-merged to m3 | Done: master head c26244eb (after T14's fixes and T11) is green on CI 46521895136 (8/8 jobs, app included) and Fuzz 46521895410 (58/58); lang_session corpus generation is m3. lang_session INITED still over the bar, accepted with backlog CAS-719. Summary: The final gate passed: every CI job and every fuzz target is green on the last commit. Re-merging lang_session's fuzz corpus cut its start-up from about 518 s to about 372 s, still above the 300 s target and two points short of the fallback check, so the developer accepted it as is and a backlog ticket now covers cutting that start-up cost. All other tickets the phase opened are done or deliberately in the backlog for 2.8. | commit: c26244eb | tasks/T15.md | logs/T15.md

## Decisions that still bind
- T1 — CAS-DOC-62 is the contract for T3-T9; a departure is recorded under Deviations and edited into the page's section in the same task.
- T2 — CAS-709 (Polynomials, done): our normal's distributed form over a constant reduced denominator is a departure to keep, not a defect; no engine phase needed.
- T3 — CI step order in job `app` includes `npm run build` before cargo clippy/test in app/src-tauri (CAS-DOC-62 §9 updated).
- T3 — every e2e scenario waits two animation frames before saveScreenshot (CAS-DOC-62 §8 updated).
- T4 — the editor is CodeMirror 6 + @codemirror/lsp-client 6.3.1 (CAS-DOC-62 §11); colouring is ours (semantic.ts); Monaco not built.
- T4 — the client's request timeout is 2147483647 ms for all requests, so a cas/run ends only by its answer or Stop (C0152).
- T4 — T4 counts done on its own jobs (coordinator, taking the expert's recommendation): CI 46406213501 green, Fuzz red only in poly_integrate; the timeout is a new task right after T4 (new Polynomials ticket, fix plus cas-poly regression test, CI and poly_integrate Fuzz green on the pushed head).
- T5 — tauri-plugin-dialog is built `default-features = false, features = ["xdg-portal"]` while tauri is 2.13 (C0153; page §7, §10).
- T6 — MathML verdict on WebKitGTK 2.52.6 (gallery, CI 46426612510): right for fractions, powers, roots, Greek, strings, numbers, under/over limits; wrong for `mfenced` (brackets and parentheses vanish) and bare text in a script `mrow` (x_1's subscript vanishes). KaTeX renders `latex` only for MathML holding `mfenced` or `msub|msup|msubsup > mrow` with a direct non-whitespace text node, and only when latex is not null (CAS-DOC-62 §6).
- T6 — the imported `<math>` gets display="block" (∑/∫ were inline size); `.math` scrolls horizontally (MathML Core has no line breaking).
-

## Rules proposed
- (none)

## Cookbook entries added
C0147 | giac's form is path-dependent: probe every path before calling ours a defect | giac,oracle,normal,departure,caseval,proptest | 2026-11-30 | 2.5/T2 | CI 46279649203 random_normal, CAS-709
C0148 | Tauri 2: build the frontend and sidecar before cargo clippy/test | tauri,ci,build | 2026-11-30 | 2.5/T3 | -
C0149 | WebKitGTK WebDriver screenshot lags the DOM: wait two animation frames | webdriver,webkit,tauri,e2e,screenshot | 2026-11-30 | 2.5/T3 | -
C0150 | Tauri mockIPC passes the Channel object: stream test messages through onmessage | tauri,vitest,mock | 2026-11-30 | 2.5/T3 | -
C0151 | WebdriverIO 9 browser.keys is a chord: type one character per call | webdriver,wdio,e2e,typing,codemirror | 2026-11-30 | 2.5/T4 | CI 46406213501, T4.c1 34682208
C0152 | @codemirror/lsp-client 6.3 traps: 3 s timeout on all requests, no sync, serverInfo dropped | codemirror,lsp,lsp-client,timeout,semantic-tokens,app | 2026-11-30 | 2.5/T4 | CI 46406213501, T4.c1 34682208
C0153 | tauri-plugin-dialog on tauri 2.13: gtk3 links conflict, use xdg-portal | tauri,dialog,cargo,gtk,links,app | 2026-11-30 | 2.5/T5 | T5.c1 09aa45e6
C0154 | cas-lsp MathML has HTML named entities; XML DOMParser needs them as numeric refs | app,mathml,domparser,xml,entities,cas-lsp | 2026-11-30 | 2.5/T6 | T6.c1 CAS-707
C0155 | WebKitWebDriver refuses a click on a tr: click a td of the row | webdriver,webkit,tauri,e2e,click,table | 2026-11-30 | 2.5/T7 | CI 46450797500, 457e2795
C0156 | Gcd over a field without GcdDomain falls to naive Euclid: subresultants on cleared denominators | gcd,subresultant,cas-poly,fuzz,timeout,quadratic,integrate,performance | 2026-11-30 | 2.5/T11 | Fuzz 46406213471, T11.c1 e43e974e CAS-710
C0157 | Screenshots of a debounced decoration: wait on a freshness attribute, not time | app,e2e,screenshot,semantic-tokens,codemirror,webdriver | 2026-11-30 | 2.5/T14 | T14.c1 c6dac56c CAS-711
C0158 | Wide math in WebKitGTK: inline KaTeX wrap fallback, left-align, KaTeX 0.19 katex-base | app,katex,mathml,wrap,css,webkit | 2026-11-30 | 2.5/T14 | T14.c1 c6dac56c, 616e2b78 CAS-712 CAS-713

## Research
R2.5-001 | phase 2.5 plan input for the Tauri desktop client (cas-lsp over LSP; no cas-core/cas-lang link) | cas-lsp protocol, server behaviour, C0139-C0143, and the random_normal carry (phase 2.4 close) | cas-lsp, cas-doc-61, protocol, cas-run, cas-interrupt, neovim, fuzz, ci, random-normal, phase-2.5 | retriever-digest | 2026-11-30 | 67 lines
R2.5-002 | phase 2.5 `## Interfaces`, Tauri 2 desktop client of cas-lsp over stdio (CAS-DOC-61) | cas-lsp wire surface for the desktop client (phase 2.5 Interfaces) | cas-lsp, lsp, protocol, cas/run, cas/symbols, cas/reset, cas/interrupt, nvim, vscode | retriever-code | 2026-11-30 | 64 lines
R2.5-003 | phase 2.5 plan `## Interfaces` inputs (Tauri app under app/, `app` CI job, docs/ops/INDEX.md, pinning a random oracle failure) | Phase 2.5 app/ CI and workspace facts | cargo-workspace, ci, gitignore, vscode, proptest, docs | retriever-code | 2026-11-30 | 96 lines
R2.5-004 | phase 2.5 plan (Desktop app I: editor, results and symbols), Context/Interfaces/Risks and editor spike | Tauri 2 editor, WebDriver and CI facts from R0-005, R0-002, R0-006 | tauri, ipc, codemirror, monaco, lsp-client, webdriver, webkitgtk, mathml, katex, ci, lean, licence | retriever-digest | 2026-11-30 | 47 lines
R2.5-005 | phase 2.5 plan `## Interfaces` and Risks (Tauri 2 desktop app; CodeMirror 6 vs Monaco spike; WebDriver e2e on ubuntu-24.04) | Phase 2.5 plan facts: CodeMirror LSP client, tauri-driver, WebdriverIO, webkit2gtk-driver, Tauri mocks/channels, WebKitGTK MathML | phase-2.5, codemirror, lsp, tauri, webdriver, webkitgtk, research | retriever-web | 2026-11-30 | 80 lines
R2.5-006 | phase 2.5 T1, the Desktop app design page (versions, CI e2e job) | Tauri 2 + WebdriverIO e2e: wdio config form, tauri-driver flags, tauri-build externalBin, registry versions, WebKit CoreMathML default | tauri, tauri-driver, tauri-build, externalBin, webdriverio, wdio, npm, katex, jsdom, mathml, webkitgtk | retriever-web | 2026-11-30 | 26 lines

## Audit
- seed: median 28k, max 28k, n=13 (phase 2.5)
- previous phase 2.4: median 27k, growth 4.2%
- CLAUDE.md: 1109 bytes (-81)
- .claude/skills/pa-external-agents/SKILL.md: 11144 bytes (unchanged)
- .claude/skills/pa-planning/SKILL.md: 8419 bytes (unchanged)
- .claude/skills/project-architect/SKILL.md: 13748 bytes (unchanged)
- .claude-state/memory/MEMORY.md: 53 bytes (unchanged)
- HOW_WE_WORK.md: 9905 bytes
- cookbook/INDEX.md: 28304 bytes
- rules/INDEX.md: 4107 bytes
### Carry audit — phase 2.5 (2026-11-30T08:40:47Z → open UTC, 1 sessions, 832 requests)

| file (read) | chars | n |
|---|---|---|
| lsp.rs | 65.5k | 4 |
| GENERATION_PLAN.md | 53.0k | 3 |
| parser.rs | 43.5k | 6 |
| grammar.rs | 41.4k | 15 |
| PHASE_PLAN.md | 36.6k | 5 |
| server.rs | 35.3k | 3 |
| lower.rs | 32.3k | 16 |
| ba8ypnu9f.txt | 31.8k | 1 |
| fuzz.yml | 28.8k | 4 |
| doc62.md | 28.7k | 2 |
| file (write) | chars | n |
|---|---|---|
| page.md | 34.3k | 1 |
| server.rs | 11.8k | 1 |
| helpers.ts | 10.4k | 10 |
| results.test.ts | 10.1k | 3 |
| results.ts | 7.3k | 1 |
| page.md | 6.6k | 5 |
| editor.e2e.ts | 5.5k | 1 |
| semantic.ts | 5.3k | 2 |
| result kind | chars | n |
|---|---|---|
| Read | 1.4M | 431 |
| bash other | 1.4M | 543 |
| Grep | 612.9k | 258 |
| tools/plan_edit.py | 239.9k | 29 |
| Glob | 37.2k | 30 |
| run.sh | 28.4k | 42 |
| other | 24.6k | 167 |
| tools/cookbook_add.sh | 17.0k | 19 |
| tools/task_log.py | 15.9k | 16 |
| Agent | 14.3k | 14 |
- spilled: 2 results, 62.9k chars on disk, 0 read whole
- whole reads over 20.0k: 0
- seed floor: retriever-code 5,948 (n 30, prev 5,948) · retriever-digest 5,933 (n 9, prev 5,933) · retriever-web 4,549 (n 10, prev 4,549)
- outline credit: 1 outlines · 0 followed by a ranged read · 0 chars credited
- warm pings: 10 pings over 3 runs, 5 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $0.2663 + relay $0.0000 + re-arm $0.0000 = $0.2663 vs rewrites replaced $4.0745, cheaper than one rewrite: yes, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 518, relay 0, re-arm 57, other 0, relay cost $0.0000
- retriever re-asks: 0 of 3 retriever briefs repeat a lookup of the same run
- noise: 25 lines 1.2k chars — usage: : 20 lines/907, No such file or directory: 5 lines/323
- price: read $0.20/Mtok · 1h write $7.96/Mtok · output $19.91/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 4509 chars, 832 requests (prev 8590 chars, 916 requests, growth -47.5%)
- candidate: audit_tool_source_prefix (ratified)
- flag: 2 whole-plan reads by pa-expert

## Agent runs
- T3 | pa-claude | partner | claude-opus-5-5 | medium | ctx 145k | $2.677 | saved $6.60 | completed | parent d0fd883b
- T1 | pa-expert | expert | claude-opus-5-5 | medium | ctx 161k | $3.048 | saved - | completed | parent d0fd883b
- T1 | retriever-digest | retriever | claude-haiku-5-5 | medium | ctx 16k | $0.006 | saved - | completed | parent ad3cf9c6
- T1 | retriever-web | retriever | claude-haiku-5-5 | medium | ctx 16k | $0.009 | saved - | completed | parent ad3cf9c6
- T2 | pa-expert | expert | claude-opus-5-5 | medium | ctx 86k | $1.475 | saved $0.71 | completed | parent d0fd883b
- T2 | pa-coder | coder | claude-opus-5-5 | medium | ctx 38k | $0.448 | saved - | completed | parent aefac052
- T3 | pa-expert | expert | claude-opus-5-5 | medium | ctx 102k | $1.944 | saved $0.85 | completed | parent d0fd883b
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 83k | $1.556 | saved - | completed | parent a2881654
- T4 | pa-expert | expert | claude-opus-5-5 | medium | ctx 151k | $3.659 | saved $4.80 | completed | parent d0fd883b
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 75k | $1.092 | saved - | completed | parent a76d4890
- T15 | pa-claude | partner | claude-opus-5-5 | medium | ctx 152k | $2.906 | saved - | completed | parent d0fd883b
- T5 | pa-expert | expert | claude-opus-5-5 | medium | ctx 99k | $1.686 | saved $6.58 | completed | parent d0fd883b
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 102k | $1.852 | saved - | completed | parent aa1417fc
- T6 | pa-expert | expert | claude-opus-5-5 | medium | ctx 126k | $2.680 | saved $6.16 | completed | parent d0fd883b
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 102k | $2.054 | saved - | completed | parent a952ff4b
- T6 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 35k | $0.012 | saved - | completed | parent a1f7ec3f
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 41k | $0.508 | saved - | completed | parent a952ff4b
- T7 | pa-expert | expert | claude-opus-5-5 | medium | ctx 87k | $1.289 | saved - | completed | parent d0fd883b
- T7 | pa-coder | coder | claude-opus-5-5 | medium | ctx 46k | $0.571 | saved - | completed | parent a610027a
- T8 | pa-expert | expert | claude-opus-5-5 | medium | ctx 92k | $1.297 | saved $0.00 | completed | parent d0fd883b
- T9 | pa-expert | expert | claude-opus-5-5 | medium | ctx 71k | $0.765 | saved $0.08 | completed | parent d0fd883b
- T10 | pa-expert | expert | claude-opus-5-5 | medium | ctx 66k | $0.750 | saved $0.10 | completed | parent d0fd883b
- T11 | pa-expert | expert | claude-opus-5-5 | medium | ctx 108k | $1.913 | saved - | completed | parent d0fd883b
- T11 | pa-coder | coder | claude-opus-5-5 | medium | ctx 66k | $0.967 | saved - | completed | parent af7dd152
- T14 | pa-expert | expert | claude-opus-5-5 | medium | ctx 115k | $2.168 | saved $0.03 | completed | parent d0fd883b
- T14 | pa-coder | coder | claude-opus-5-5 | medium | ctx 77k | $1.370 | saved - | completed | parent a07a2896
- T15 | pa-expert | expert | claude-opus-5-5 | medium | ctx 59k | $0.876 | saved $0.01 | completed | parent d0fd883b
- T15 | pa-claude | partner | claude-opus-5-5 | medium | ctx 69k | $0.617 | saved - | completed | parent d0fd883b

## Discussions
- I6 | later: Language/Language server look at `z := 1 +` returning two skipped statements on one line from cas/run (T4 saw 5 i | deferred:2.6

## Deferred
- T13 | superseded — final gate again: CI and Fuzz green after the review fixes and T11, lang_session re-merged to m3
- T12 | superseded — final gate again: CI and Fuzz green on the head after T9's fixes and T11, lang_session re-merged to m3
- from T15: CAS-719 (Language, backlog): cut lang_session's replay cost; candidates the ball-power size guard (R209) and a tighter -max_len for this target. (unconsumed)
- I6 (deferred:2.6): later: Language/Language server look at `z := 1 +` returning two skipped statements on one line from cas/run (T4 saw 5 i

## Changes
<!-- appended by plan_edit.py append-change; never hand-edited -->
- 2026-11-30 router: T1 next -> done
- 2026-11-30 router: T2 next -> done
- 2026-11-30 router: T3 next -> done
- 2026-11-30 planner: added T11 — poly_integrate fuzz timeout: fix the latent cas-poly slowdown under a new ticket
- 2026-11-30 router: T4 next -> done
- 2026-11-30 router: T5 next -> done
- 2026-11-30 router: T6 next -> done — expert reported done: CI 46440247147 and Fuzz 46440247022 green on 2fcabbfd, CAS-707 done
- 2026-11-30 router: run order: T7, then T11, then T8; T8 waits for T11 (poly_integrate fuzz fix) even though its deps do not list it
- 2026-11-30 router: T7 next -> done
- 2026-11-30 router: T8 next -> done
- 2026-11-30 planner: added T12 — final gate again: CI and Fuzz green on the head after T9's fixes and T11, lang_session re-merged to m3
- 2026-11-30 router: run order: T9 (review and its fixes), then T11, then the new final gate, then T10; T8's gate on f35e4b10 does not cover T11 or the review fixes
- 2026-11-30 planner: added T13 — final gate again: CI and Fuzz green after the review fixes and T11, lang_session re-merged to m3
- 2026-11-30 router: T13 queued -> superseded — added with a self-dependency (deps T11,T13); replaced by the gate task after the review-fix task
- 2026-11-30 router: T12 queued -> superseded — its deps (T9,T11) miss the review-fix task; replaced by a gate with deps T11 and the fix task
- 2026-11-30 planner: added T14 — T9 review fixes: colouring in shots, left-aligned and wrapped results; 2.8 tickets for the rest
- 2026-11-30 planner: added T15 — final gate again: CI and Fuzz green after the review fixes and T11, lang_session re-merged to m3
- 2026-11-30 router: T9 next -> done — developer reviewed the 13 screenshots: fix a, b, c in 2.5 (T14), d to h become 2.8 tickets
- 2026-11-30 router: T10 next -> done
- 2026-11-30 router: T11 next -> done
- 2026-11-30 router: T14 next -> done
- 2026-11-30 router: T15 done-when clarified: lang_session INITED 372 s with 38% of FUZZ_TIME left and Done 3.0x INITED is accepted (Fuzz 46521895410 green, the target fuzzes); the miss is recorded in tasks/T15.md and a Language backlog ticket covers cutting lang_session's replay cost (ball-power size guard per R209, or a tighter -max_len)
- 2026-11-30 router: T15 next -> done

## Plain-English Recap
Phase 2.5, Desktop app I: editor, results and symbols, closed on the developer's yes. Final gate on c26244eb: CI 46521895136 green (8 jobs: fmt, clippy, test, oracle, fuzz-check, editors, neovim, app) and Fuzz 46521895410 green (58 jobs). Design page CAS-DOC-62 (Lific draft). Built under app/ (package cas-app): a Tauri 2 shell spawning cas-lsp as a sidecar over IpcTransport, with CI job app (ubuntu-24.04: vitest, app clippy/test, WebdriverIO under xvfb, artifact app-e2e, 13 scenarios with screenshots) (T3); editor CodeMirror 6 with @codemirror/lsp-client 6.3.1 (completion, hover, signature help, diagnostics), semantic colouring app/src/semantic.ts (147 lines); Monaco not built, about 30 more packages (T4); open/save via the dialog portal (T5); results pane: cas/run MathML per statement, KaTeX 0.19.1 only where WebKitGTK 2.52.6 fails (mfenced, bare text in a script mrow), statuses, messages, click-to-select, stale marking, Stop (cas/interrupt), Reset (T6); symbols view with jump-to-definition (T7); screenshot review (T9); fixes from it: colour waits on a tokens-match mark (timing artefact of the 300 ms debounce), left-aligned results, wide results wrap (T14, CAS-711 to 713). Fixes: random_normal is a recorded departure on our side (ours 1/3 - x/3, giac (-x+1)/3), pinned row plus exact skip, CAS-709 (T2); poly_integrate fuzz timeout, quadratic::pair gcd now subresultants on cleared denominators, 5x faster, CAS-710 (T11); lang_session corpus re-merged under m3, 55,242 to 19,777 files, INITED about 372 s (from 518), 38% of FUZZ_TIME against R209's 40%, Done 3.0x INITED; miss accepted, CAS-719 backlog (T15). Rule M15 active (the expert pushes, coders never push), T8 superseded. Lific CLI has a comment command (T1). Open: CAS-714 to 718 for 2.8 (empty row for definitions, no file name or dirty mark, signature tooltip covers the line above, ball radius not shown, split `z := 1 +` for the Language server); CAS-719; wrap decided at draw time, no re-wrap on resize; screenshots only as expiring CI artifacts; a coder ran a local BLESS=1 cas-lang test in T6 against the CI-only rule and R74 (files removed, not repeated); CAS-DOC-57 to 62 are drafts; T3's timeout-minutes 45 waits for a cold-run figure; MathML Core in cas-lang (would retire KaTeX) is an inbox item; the giac 2.1 move is the developer's call before 2.6's planning.
