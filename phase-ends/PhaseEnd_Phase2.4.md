# PhaseEnd — Phase 2.4: Language server II: running code (implements Gen 2.4)
Approved: 2026-11-29 | Closed: 2026-11-30 | Planner: claude-opus-5-5/xhigh | Tasks: 13 done, 0 superseded

## Milestone
Milestone: `cas-lsp` runs a document on request and lists the symbols it defined through custom requests (`cas/run`, `cas/symbols`), answers completion and hover while a long evaluation runs, stops it on cancel, and shows each statement's result as an inlay hint in any editor; a headless Neovim test drives it on CI, CI and Fuzz pass on the pushed head, and the tickets are done (`gh run list --branch master --limit 2`).
Confirmed by the developer at the close.

## Tasks
- T1 — design page sections for running code, and the phase's tickets | Done: CAS-DOC-61 has §16-§23 (threads, custom methods, cancel and interrupt, inlay hints and executeCommand, cas-lang additions, tests, fuzzing runs, editors) plus 2.4 lines in §1-§3, §12, §14, §15; Lific tickets CAS-690..701 cover every change. Summary: The phase now has its contract for running code. Each document's session lives on its own worker thread and is never shared; the server keeps answering other requests while code runs; a run can be stopped by a cancel or an interrupt and the session keeps what ran. The page fixes the shapes of the new requests, what the inline hints show and when they go stale, how tests and the fuzzer drive runs without depending on timing, and how VS Code and a headless Neovim job use it. | commit: - | tasks/T1.md | logs/T1.md
- T2 — the two seed-dependent CI reds: the symbols property's lambda in a rule head and is_irreducible on squares (CAS-688, CAS-689) | Done: lowering and the symbol index agree on a lambda inside a rule head (lowering fixed, CAS-DOC-60 §4 states it); the is_irreducible sweep skips giac's wrong class (constant times a square of a polynomial in x and y). CI 46257222112 green; Fuzz 46257222109 completed red only in complex_fns (OOM, cas-num, untouched; CAS-702). Summary: Two tests failed at random on CI. In the first, the editor's name index and the language's lowering disagreed about `f(x-> n = 1) := x^n`: lowering made every name inside the lambda a pattern of the rule, even the lambda's own parameter. Now a lambda written in a rule's arguments is a plain function value, as the index already read it, and the design page says so. In the second, giac wrongly calls a power of a polynomial in several variables irreducible, such as (x*y-2)^2. Probes pinned the class, the random sweep now skips exactly those inputs, and the shrunk input is a recorded departure. | commit: 64c5a8f2 | tasks/T2.md | logs/T2.md
- T3 — lang_session fuzzes again: its seed pass within the budget | Done: lang_session now fuzzes (Done 61166-87825 runs against INITED ~24k) with watchdog 100 ms / repeat 1 ms; INITED 299-471 s, not reliably within 300 s. Summary: The session fuzz target used to spend its whole ten minutes re-reading its corpus and never fuzzed. Shortening the watchdog roughly halved that start-up, so it now fuzzes for several minutes each run, but the start-up still runs 300-470 s. Measurements inside the target show that about 40% of it is spent in factorials of large floating-point numbers (such as 500.0!!), which ignore the watchdog and run for seconds each; no setting in the fuzz harness reaches them. The fix belongs in cas-num's ball Gamma, which is outside this task's files. | commit: - | tasks/T3.md | logs/T3.md
- T4 — cas-lang session queries for the server: result values, a run-level interrupt, the definitions list | Done: `Output` carries `value: Option<ShownValue>` and `progress: Progress`; an interrupt stops the whole run and is never lost; `Session::definitions()` lists values, rules and assumptions with text, range and run; CAS-691..693. Summary: The session now gives the server everything it needs to show results and stop runs without looking inside the engine. Each result comes with the value it printed, so the server can print it again as LaTeX or MathML without evaluating it again. An interrupt now ends the whole run, not just one statement, and an interrupt that arrives between statements or before the run is no longer lost. A new query lists what the user has defined, with where each definition was written. | commit: 9a31870f | tasks/T4.md | logs/T4.md
- T5 — the server runs documents on workers: cas/run, cancel, cas/interrupt, cas/reset | Done: cas-lsp runs a document's statements on a per-document `cas-run` worker that owns its Session; `cas/run` (whole/range), `cas/reset`, `cas/interrupt`, `$/cancelRequest`, panic recovery, select loop, `experimental.cas.version` 1; CAS-694, CAS-695 done. Summary: The language server can now run code. Each document that runs gets its own background thread holding its session, so the editor keeps getting hover and completion answers while a long computation runs. A run can be stopped by cancelling it or interrupting the document. Either way it answers with what ran, the session keeps what earlier statements defined, and a reset gives a fresh session. A crash inside a run answers an error and the next run starts clean. CI and the fuzz run passed on the task's head. | commit: d1ec1602 | tasks/T5.md | logs/T5.md
- T6 — what a run showed: cas/symbols, inlay hints with each result, workspace/executeCommand cas.run | Done: after a run, `textDocument/inlayHint` shows each result, `cas/symbols` lists the session's definitions, refresh goes to clients that support it, `workspace/executeCommand` `cas.run` runs; CAS-696..698. Summary: The editor can now show what running a document gave: each statement's result, or its error, appears at the end of its line, and a new request lists what the session has defined, with where each definition is written. Once the text is edited, the hints disappear and the definitions lose their positions until the next run, so nothing stale is shown next to changed text. Editors with a generic command menu can run a document through a standard command. CI and the fuzz run passed on the task's head. | commit: 27f3d802 | tasks/T6.md | logs/T6.md
- T7 — the lsp fuzz target runs code: run, cancel, interrupt, reset, symbols, hints | Done: the `lsp` fuzz target sends cas/run (whole, range, executeCommand cas.run), cas/symbols, cas/reset, cas/interrupt, $/cancelRequest and inlayHint from scripts on an inline server under lang_session's limits and a 100 ms watchdog; CAS-699 done. Summary: The language server's fuzzer now runs code the way an editor would: it runs whole documents and selections, interrupts and cancels runs, resets the session, and asks for the hints and definitions a run leaves. It checks that every request gets exactly one answer, that every position it gets back lies in the right text, and that the server keeps answering after a stopped run. Running code on every corpus input made the fuzzer's start-up too slow, so as the design page allows, only mutated inputs run code; the start-up is back under five minutes and the fuzzer spends most of its time fuzzing. No crash was found. | commit: bbef7866 | tasks/T7.md | logs/T7.md
- T8 — editors: the VS Code Run command and a headless Neovim CI job | Done: VS Code offers CAS: Run and CAS: Stop on cas documents; CI job `neovim` drives cas-lsp from pinned headless Neovim v0.12.6 through editors/nvim/check.lua (8 checks), green on CI 46314508752 and Fuzz 46314508772 on 89e159e9; CAS-700, CAS-701 done. Summary: The VS Code extension now has Run and Stop buttons for cas files: Run sends the document (or the selection) to the server and the results appear as inline hints, and Stop interrupts a run. A new CI job starts a real, independently written editor (Neovim, at a fixed version whose download is checked against its published digest) against our server and checks completion, hover, diagnostics, running, the definitions list, the inline results and cancelling a run that never ends. It passed on its first CI run. | commit: 89e159e9 | tasks/T8.md | logs/T8.md
- T9 — CI and Fuzz green on the pushed head, the phase's tickets done | Done: head a5542561 pushed; CI 46352772339 (7 jobs, neovim included) and Fuzz 46352772327 (58 jobs, lsp and lang_session included) green; every phase ticket done, CAS-687 backlog; docs match. Summary: The phase's final check passed. The last fixes (complex-function fuzz memory, large factorials, the session fuzzer's corpus re-merge) had landed in T11 to T13. This attempt confirmed every ticket in the tracker, corrected the top-level README and AGENTS.md, which still described the server as never evaluating anything and left out two CI jobs, then pushed and saw both workflows go green on that head. | commit: a5542561 | tasks/T9.md | logs/T9.md
- T10 — phase cleanup | Done: every file in .run/2.4/ checked; all the project needs from it already lives in Lific, the cookbook, the giac README or the task summaries; nothing moved. Summary: The phase's scratch folder was checked file by file before the close deletes it. The design pages on Lific match the latest local copies, every cookbook draft was already banked, the giac probe outcomes are written in the giac README, and the CI and fuzz numbers are in the task summaries. Nothing had to be moved, so the folder can go. | commit: - | tasks/T10.md | logs/T10.md
- T11 — complex_fns fuzz out of memory in cas-num (CAS-702) | Done: complex_fns no longer asks MPC asin/acos/acosh at Re(z^2) = 1 (asinh at -1), where MPC 1.4.1 hangs (CAS-702); cas-num test pins our acos there; CI and Fuzz green on 503e668b; CAS-702 done. Summary: The fuzzer's out-of-memory input asks for the complex arccosine of -257/32 + 255/32 i, a point where x^2 - y^2 is exactly 1. Our own arccosine answers in under a millisecond with no memory growth; the reference library the fuzz target checks against (MPC) loops and exhausts memory on every such point. The fix therefore belongs in the fuzz target's oracle, not in cas-num as the plan assumed, so after the coordinator agreed, the fuzz target skips exactly those points, and a cas-num test checks our answer there by an identity. | commit: 503e668b | tasks/T11.md | logs/T11.md
- T12 — large float factorials: Ball::gamma bounded and interruptible (cas-num) | Done: CAS-703 fix green on CI and Fuzz (head 1bc83298): Ball::gamma_until polls the interrupt, huge inexact balls give Indeterminate at once, a real ball's `!`/Gamma whose size passes number_bits stays; timed test in cas-num. lang_session INITED still 312-360 s, not within 300 s. Summary: Factorials and Gamma of floating-point numbers can no longer run on after a stop request, and the ones that would only produce a meaningless or oversized result now finish at once or stay unevaluated, as exact factorials already did. The fuzz session target got about a fifth faster per input, but its start-up pass still takes 312-360 seconds against the 300-second target. Measurement shows the remaining time is spread over the whole corpus (about 9 ms per input over 17,500+ growing files), not in factorials: float powers, symbolic double factorials and ordinary inputs. Meeting the 300 s target needs a decision outside this task: shrink the corpus, or guard more operations. | commit: - | tasks/T12.md | logs/T12.md
- T13 — lang_session: re-merge its corpus, then settle CAS-690 and CAS-703 on measured numbers | Done: lang_session's corpus re-merged under cache generation m2; INITED 201.6 s and 241.7 s after INFO: Seed in two Fuzz runs, inside 300 s; CAS-690 and CAS-703 done. Summary: The session fuzz target's saved inputs were merged again under today's limits and the new Gamma guards, which dropped the redundant slow inputs. Its start-up pass now takes about 200-240 seconds instead of 312-360, inside the 300-second target, and it then fuzzes for six to seven minutes. Both tickets are closed as originally written, so no relaxed target and no follow-up ticket were needed. | commit: 1efa2f4c | tasks/T13.md | logs/T13.md

## Decisions that still bind
- T1 — CAS-DOC-61 §16-§23 is the contract for T3-T8; a departure is recorded under Deviations and edited into the page's section in the same task.
- T2 — a lambda in a user rule's arguments is a value matched as written: it binds its own parameters, its other names are uses, none is a rule parameter (CAS-DOC-60 §4, CAS-688). The page was silent; the alternative (its names become rule parameters) would give the lambda's own parameter two meanings.
- T4 — `run` never clears the interrupt; whoever holds the handle owns it (the server: a fresh handle per job via `set_interrupt`). Once seen set before a statement, the run stays stopped even if cleared.
-

## Rules proposed
- T2 — none
- T3 — none
- T7 — none
- T9 — none
- T12 — none
- T13 — none

## Cookbook entries added
C0139 | Headless Neovim LSP: a cancelled request's answer is seen via client.requests, not the handler | neovim,lsp,cancel,ci,headless,pin | 2026-11-29 | 2.4/T1 | CAS-DOC-61 §23, Neovim v0.12.6 rpc.lua
C0140 | Session interrupt tests: thread + recv_timeout, cfg(test) hook for between statements | interrupt,session,test,thread,timeout,cas-lang | 2026-11-29 | 2.4/T4 | T4.c1 3bbb5c8b, 9a31870f
C0141 | Threaded server tests with no timing: stop right after queuing, accept interrupted or notRun | lsp,thread,test,cancel,interrupt,timing,cas-lsp | 2026-11-29 | 2.4/T5 | T5.c2 d1ec1602
C0142 | Seeded fuzz target: costly work behind script bytes only, not the empty-script default | fuzz,libfuzzer,seed,inited,lsp,ci | 2026-11-29 | 2.4/T7 | Fuzz 46303481332, 46309118476
C0143 | Headless Neovim LSP checks: 'eol' shifts end-of-source diagnostics, hints need a window, null is vim.NIL | neovim,lsp,headless,ci,inlay-hints,diagnostics | 2026-11-29 | 2.4/T8 | T8.c1 89e159e9, CI 46314508752
C0144 | Fuzz OOM with an external oracle: time ours and the oracle apart; skip its exact hang predicate | fuzz,oom,oracle,mpc,mpfr,complex,debugging | 2026-11-29 | 2.4/T11 | CAS-702 Fuzz job 141328495948
C0145 | Time engine steps on CI with a test that fails on purpose (R74) | ci,timing,profile,diagnosis,fuzz,test | 2026-11-30 | 2.4/T12 | T12 0390ce9d/23c88ca6
C0146 | Re-merge one seeded fuzz target via a per-target generation tag in its cache key | fuzz,libfuzzer,seed,corpus,merge,actions-cache,ci | 2026-11-30 | 2.4/T13 | T13 1efa2f4c, Fuzz 46341515936/46347321637

## Research
R2.4-001 | verify 9 claims for CAS-688 (proptest stable_under_an_edit_elsewhere) and CAS-689 (giac sweep random_is_irreducible); read-only | CAS-688 / CAS-689 claim check (props.rs, symbols.rs, lower.rs, polytools_three.rs) | cas-688, cas-689, proptest, symbols, lowering, giac, polytools, is_irreducible, sweep | retriever-code | 2026-11-29 | 38 lines
R2.4-002 | phase 2.4 plan `## Interfaces` (cas-lsp owns one Session per document on a worker; cas/run, cas/interrupt, cas/symbols) | cas-lang session surface for a cas-lsp worker thread | cas-lang, cas-core, session, interrupt, thread, limits, printers | retriever-code | 2026-11-29 | 63 lines
R2.4-003 | phase 2.4 plan `## Interfaces`: map current cas-lsp, fuzz, CI and VS Code wiring | cas-lsp 2.4 interface wiring (partial: tool budget reached) | cas-lsp, fuzz, ci, vscode, lsp, interfaces | retriever-code | 2026-11-29 | 85 lines
R2.4-004 | phase 2.4 plan (Context, Interfaces, Risks, per-task Research citations) | Phase 2.4 (LSP runs code): what the five reports hold for evaluation, custom requests, result display, cancellation, headless tests | lsp, lsp-server, lsp-types, cancellation, send, session, lean, inlay-hints, neovim, zed, headless-test, phase-2.4 | retriever-digest | 2026-11-29 | 39 lines
R2.4-005 | phase 2.4 plan, Rust CAS language server (lsp-server + lsp-types), headless Neovim CI test | Neovim headless LSP CI and LSP 3.17 inlay/cancel facts for CAS server phase 2.4 | neovim, lsp, inlay-hint, cancel, lsp-types, lsp-server, rust-analyzer, lean4, ci | retriever-web | 2026-11-29 | 70 lines
R2.4-006 | phase 2.4 T1 (CAS-DOC-61 design page sections) | PHASE_PLAN Rationale and Risks: recommendations for the four design points | phase-2.4, plan, rationale, interrupt, output, threading, stale-ranges | retriever-digest | 2026-11-29 | 39 lines

## Audit
- seed: median 27k, max 28k, n=15 (phase 2.4)
- previous phase 2.3: median 26k, growth 2.1%
- CLAUDE.md: 1109 bytes (-81)
- .claude/skills/pa-external-agents/SKILL.md: 11144 bytes (unchanged)
- .claude/skills/pa-planning/SKILL.md: 8419 bytes (unchanged)
- .claude/skills/project-architect/SKILL.md: 13748 bytes (unchanged)
- .claude-state/memory/MEMORY.md: 53 bytes (unchanged)
- HOW_WE_WORK.md: 9237 bytes
- cookbook/INDEX.md: 26216 bytes
- rules/INDEX.md: 3954 bytes
### Carry audit — phase 2.4 (2026-11-29T11:03:31Z → open UTC, 1 sessions, 916 requests)

| file (read) | chars | n |
|---|---|---|
| lsp.rs | 131.1k | 8 |
| session.rs | 107.4k | 17 |
| doc61.md | 81.6k | 7 |
| server.rs | 56.8k | 4 |
| GENERATION_PLAN.md | 53.0k | 3 |
| parser.rs | 45.9k | 8 |
| grammar.rs | 44.7k | 18 |
| gamma.rs | 34.2k | 2 |
| lower.rs | 32.3k | 16 |
| fuzz.yml | 28.8k | 4 |
| file (write) | chars | n |
|---|---|---|
| sections24.md | 35.2k | 1 |
| lsp.rs | 29.4k | 22 |
| worker.rs | 8.8k | 1 |
| run.rs | 7.9k | 1 |
| threads.rs | 7.7k | 1 |
| check.lua | 7.6k | 2 |
| T1.md | 6.1k | 1 |
| T5.c1.md | 5.2k | 1 |
| result kind | chars | n |
|---|---|---|
| bash other | 1.5M | 591 |
| Read | 1.4M | 337 |
| Grep | 503.4k | 233 |
| tools/plan_edit.py | 327.0k | 30 |
| tools/commit_task.sh | 49.8k | 35 |
| Glob | 36.6k | 25 |
| run.sh | 32.3k | 53 |
| tools/outline.py | 22.3k | 11 |
| tools/task_log.py | 19.4k | 21 |
| other | 13.9k | 146 |
- whole reads over 20.0k: 0
- seed floor: retriever-code 5,933 (n 27, prev 5,933) · retriever-digest 5,926 (n 6, prev 5,926) · retriever-web 4,406 (n 7, prev 4,406)
- outline credit: 9 outlines · 2 followed by a ranged read · 51.6k chars credited
- warm pings: 17 pings over 5 runs, 5 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $0.3669 + relay $0.0000 + re-arm $0.0000 = $0.3669 vs rewrites replaced $3.4301, cheaper than one rewrite: yes, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 491, relay 0, re-arm 37, other 0, relay cost $0.0000
- retriever re-asks: 0 of 2 retriever briefs repeat a lookup of the same run
- noise: 25 lines 1.2k chars — usage: : 21 lines/992, No such file or directory: 3 lines/178, warning: in the working copy of: 1 lines/40
- price: read $0.20/Mtok · 1h write $7.96/Mtok · output $19.91/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 4217 chars, 916 requests (prev 6935 chars, 792 requests, growth -39.2%)
- candidate: audit_tool_source_prefix (ratified)
- flag: 2 whole-plan reads by pa-expert

## Agent runs
- T7 | pa-claude | partner | claude-opus-5-5 | medium | ctx 117k | $1.968 | saved $11.29 | completed | parent d0fd883b
- T1 | pa-expert | expert | claude-opus-5-5 | medium | ctx 215k | $4.901 | saved - | completed | parent d0fd883b
- T1 | retriever-digest | retriever | claude-haiku-5-5 | medium | ctx 12k | $0.004 | saved - | completed | parent a99d2ecc
- T2 | pa-expert | expert | claude-opus-5-5 | medium | ctx 109k | $2.218 | saved - | completed | parent d0fd883b
- T3 | pa-expert | expert | claude-opus-5-5 | medium | ctx 105k | $2.152 | saved - | completed | parent d0fd883b
- T4 | pa-expert | expert | claude-opus-5-5 | medium | ctx 108k | $2.204 | saved $1.56 | completed | parent d0fd883b
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 111k | $2.221 | saved - | completed | parent a5623a30
- T5 | pa-expert | expert | claude-opus-5-5 | medium | ctx 91k | $1.579 | saved $14.78 | completed | parent d0fd883b
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 127k | $2.579 | saved - | completed | parent a1d083ff
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 78k | $1.084 | saved - | completed | parent a1d083ff
- T6 | pa-expert | expert | claude-opus-5-5 | medium | ctx 96k | $1.625 | saved $6.99 | completed | parent d0fd883b
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 125k | $2.237 | saved - | completed | parent a8c4022c
- T7 | pa-expert | expert | claude-opus-5-5 | medium | ctx 109k | $1.883 | saved $3.35 | completed | parent d0fd883b
- T7 | pa-coder | coder | claude-opus-5-5 | medium | ctx 80k | $1.304 | saved - | completed | parent a33b8495
- T8 | pa-expert | expert | claude-opus-5-5 | medium | ctx 81k | $1.320 | saved $2.14 | completed | parent d0fd883b
- T8 | pa-coder | coder | claude-opus-5-5 | medium | ctx 80k | $1.338 | saved $0.65 | completed | parent a3ee7f62
- T8 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 35k | $0.011 | saved - | completed | parent ae4f1243
- T9 | pa-expert | expert | claude-opus-5-5 | medium | ctx 67k | $0.717 | saved - | completed | parent d0fd883b
- T10 | pa-claude | partner | claude-opus-5-5 | medium | ctx 113k | $1.720 | saved - | completed | parent d0fd883b
- T11 | pa-expert | expert | claude-opus-5-5 | medium | ctx 92k | $1.593 | saved $1.29 | completed | parent d0fd883b
- T11 | pa-coder | coder | claude-opus-5-5 | medium | ctx 52k | $0.564 | saved - | completed | parent a6292b76
- T11 | pa-coder | coder | claude-opus-5-5 | medium | ctx 42k | $0.501 | saved - | completed | parent a6292b76
- T9 | pa-expert | expert | claude-opus-5-5 | medium | ctx 50k | $0.442 | saved - | completed | parent d0fd883b
- T12 | pa-expert | expert | claude-opus-5-5 | medium | ctx 144k | $3.571 | saved $0.59 | completed | parent d0fd883b
- T12 | pa-coder | coder | claude-opus-5-5 | medium | ctx 75k | $1.146 | saved - | completed | parent a427ffce
- T13 | pa-expert | expert | claude-opus-5-5 | medium | ctx 75k | $1.155 | saved - | completed | parent d0fd883b
- T9 | pa-expert | expert | claude-opus-5-5 | medium | ctx 63k | $0.767 | saved - | completed | parent d0fd883b
- T10 | pa-expert | expert | claude-opus-5-5 | medium | ctx 49k | $0.470 | saved - | completed | parent d0fd883b

## Discussions
- (none)

## Deferred
- from T13: T9's CAS-690 INITED check is met (201.6 s, 241.7 s); the merge cost one Fuzz run ~8 min extra in lang_session's job. (unconsumed)

## Changes
<!-- appended by plan_edit.py append-change; never hand-edited -->
- 2026-11-29 router: T1 next -> done
- 2026-11-29 router: T2 next -> done
- 2026-11-29 planner: added T11 — complex_fns fuzz out of memory in cas-num (CAS-702)
- 2026-11-29 router: T3 next -> done
- 2026-11-29 planner: added T12 — large float factorials: Ball::gamma bounded and interruptible (cas-num)
- 2026-11-29 router: T4 next -> done
- 2026-11-29 router: T5 next -> done
- 2026-11-29 router: T6 next -> done
- 2026-11-29 router: T7 next -> done
- 2026-11-29 router: T8 next -> done
- 2026-11-29 partner: T9 next -> queued — the final gate waits for T11 (CAS-702) and T12 (CAS-690), which must land first
- 2026-11-29 partner: T11 queued -> next — CAS-702 fix runs before the final gate (R199), then T12, then T9
- 2026-11-29 partner: T9 set back to queued: its gate runs after T11 (CAS-702) and T12 (CAS-690); order T11, T12, T9
- 2026-11-29 partner: T11 done-when clarified: CAS-702's cause is MPC 1.4.1 (the complex_fns oracle) looping on asin/acos/acosh at Re(z^2) == 1 and asinh at Re(z^2) == -1, not cas-num. The fix goes in fuzz/fuzz_targets/complex_fns.rs (oracle answers Unknown on exactly those points, exact rug check, comment naming MPC 1.4.1 and CAS-702; fuzz/README.md note if it lists oracle rules); files widen to that target and fuzz/README.md. Kept: a cas-num regression test of acos at -257/32 + 255/32 i, prec 4997 (finite, cos(acos z) encloses z), complex_fns green on the pushed head, CAS-702 done. No algorithm chapter change.
- 2026-11-30 router: T11 next -> done
- 2026-11-30 partner: T9 next -> queued — the final gate waits for T12 (CAS-690), which has not run
- 2026-11-30 partner: T12 queued -> next — T12 runs before the final gate T9 (R205)
- 2026-11-30 partner: T9 back to queued a second time and T12 set next: the router promoted T9 over T12 because T12 is not in T9's deps; T9 runs only after T12 is done
- 2026-11-30 partner: T12 next -> done — gamma work green (CAS-703, CI 46336085495, Fuzz 46336085526 on 1bc83298), the INITED check moves to a new task
- 2026-11-30 planner: added T13 — lang_session: re-merge its corpus, then settle CAS-690 and CAS-703 on measured numbers
- 2026-11-30 partner: T13 queued -> next — runs before the final gate T9
- 2026-11-30 partner: T12 done on its green gamma work (CAS-703). Its INITED check moves to T13 (corpus re-merge, then a restated check if 300 s is still missed). T9's lang_session clause follows T13's outcome. T9 runs after T13.
- 2026-11-30 router: T13 next -> done
- 2026-11-30 router: T9 next -> done
- 2026-11-30 router: T10 next -> done

## Plain-English Recap
Phase 2.4, Language server II: running code, closed on the developer's yes. Final gate on a5542561: CI 46352772339 green (fmt, clippy, test, oracle, fuzz-check, editors, neovim) and Fuzz 46352772327 green (58 jobs). CAS-688 to CAS-703 are done, and CAS-687 stays in the backlog. Built to CAS-DOC-61 §16-23 (still a Lific draft, T1). cas-lang (T4): Output carries the printed value; a run-level interrupt with a fresh flag per job, never cleared by run, checked before each statement; Session::definitions(); Interrupt and Limits re-exported. cas-lsp (T5, T6): one cas-run worker thread per document (8 MiB stack) that owns its Session; the main loop selects on the client and the workers (crossbeam-channel 0.5.17); cas/run over the whole document or a range (text, LaTeX, MathML per statement); $/cancelRequest answers -32800 with partial data, and cas/interrupt answers stopped: interrupted; cas/reset; a worker panic answers -32603 and the next run gets a fresh session; experimental.cas.version 1; cas/symbols; inlay hints after a run, with refresh only when the client supports it; workspace/executeCommand cas.run; an inline mode for tests and the fuzzer. The lsp fuzz target runs code through scripts only (INITED 247 s, T7). Editors (T8): VS Code commands CAS: Run (cas.runDocument) and CAS: Stop; a CI job neovim on v0.12.6, sha256-checked, running editors/nvim/check.lua with 8 checks. Fixes: CAS-688, where a lambda in a rule's arguments is a plain value (lower.rs, CAS-DOC-60 §4), and CAS-689, giac's wrong is_irreducible on multivariate squares, now skipped and kept as departure rows (T2). CAS-702: MPC 1.4.1 hangs on asin, acos and acosh where Re(z^2) == 1 and asinh where Re(z^2) == -1, so the complex_fns oracle answers Unknown there, and cas-num gets the test acos_at_unit_real_square (T11). CAS-703: Ball::gamma_until is interruptible, huge inexact balls give Indeterminate at once, and a real-ball `!` or Gamma stays when its size passes number_bits (T12). CAS-690: lang_session's watchdog is 100 ms then 1 ms (T3), and its corpus is re-merged under its own generation m2, giving INITED 202-242 s and Done 118k-128k runs (T13). Rules T5 (no git stash) and T8 (who pushes) are active. Cookbook C0139-C0146. Open: lang_session's corpus keeps growing, so bump m3 when INITED nears 300 s; the random_normal oracle sweep failed once on a random input with no ticket (2.5 planning); rule T8's wording still holds both options and should be narrowed to "the expert pushes" with the developer's confirm; CAS-702 has no closing note in Lific; CAS-DOC-57 to 61 are drafts; 3 npm advisories are left alone; the giac 2.1 move is the developer's call before 2.6; Integrate's DiracDelta and piecewise paths go to 2.6; the note-only commits after a5542561 are unpushed.
