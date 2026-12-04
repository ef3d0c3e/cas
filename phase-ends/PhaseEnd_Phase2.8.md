# PhaseEnd — Phase 2.8: Desktop app II: graphs (implements Gen 2.8)
Approved: 2026-12-04 | Closed: 2026-12-04 | Planner: claude-opus-5-5/xhigh | Tasks: 13 done, 0 superseded

## Milestone
Milestone: The desktop app draws every graphic the plot commands return, inline in the results and in a graph view: 2D with pan and zoom that re-sample through `cas/plot`, 3D surfaces that rotate, legends and axes, and export to SVG and PNG; its CI job passes with end-to-end tests on the drawn data, the developer has reviewed the screenshots, and the tickets are done (`gh run list --branch master --limit 2`).
Confirmed by the developer at the close.

## Tasks
- T1 — CAS-DOC-62 extended for graphs, the plotting library settled, the phase's tickets | Done: CAS-DOC-62 gains §13-§19 (library, drawing rules, layout, re-sample protocol, export, test seam and scenarios, carried tickets), plus 2.8 lines in §4, §10 and §12; tickets CAS-744..749 are filed and CAS-714..717 are annotated. Summary: The app now has its contract for graphs. Graphs use Plotly.js, as the prebuilt 3D-capable partial bundle loaded on the first graphic. The page says how each kind of plot the server sends is drawn, where graphs appear (small and static in each result row, large and interactive in a new graph column), when zooming asks the server for fresh samples and how out-of-date answers are ignored, how a graph is saved as SVG or PNG, and how CI proves 3D drawing works under the virtual display. It also settles the four leftover app remarks from 2.5's review. The ball's missing radius turned out to be a server printing matter. | commit: - | tasks/T1.md | logs/T1.md
- T2 — Plotly.js in the app: graphic types, a first graph view, WebGL proven under xvfb on CI | Done: the app draws a statement's graphics (curves and surfaces so far) inline and in a graph view through Plotly gl3d 4.3.1, loaded on the first graphic; WebGL proven on CI with a 24-bit xvfb screen; CAS-744 done. Summary: Results that are plots now show as pictures: a 2D curve as a small static plot in its row, a 3D surface as a rendered image, and a click opens a large interactive graph column beside the results. CI proves that 3D drawing really works in the test machine's virtual display: the scene has a live WebGL context and its picture is not blank. Only one environment change was needed (a 24-bit virtual screen). A security-policy warning that had gone unseen since 2.5, from the app's own messaging channel, was found and fixed on the way. | commit: e83fd174 | tasks/T2.md | logs/T2.md
- T3 — 2D lines and marks drawn with axes and legends, inline and in the graph view | Done: figure.ts draws point, segment, line, vector, polygon and text with style, legends and the full 2D view mapping; e2e graphs-2d gallery green on CI 47313431495; CAS-745 done. Summary: Plots of lines and marks now look like their giac counterparts: curves break at poles, points carry their marker shape and labels, infinite lines span the window and follow zooming, vectors are arrows, and text sits in its quadrant. Axes follow each plot's settings (hidden axes, frames, ticks, units, names, colours, title, equal scale). A test gallery of eighteen plot commands runs on CI, checks what is handed to the plotting library for each, and photographs the whole gallery and the large graph view. | commit: f282c085 | tasks/T3.md | logs/T3.md
- T4 — 2D regions: polygons, cells, arcs and the statistics plots | Done: figure.ts draws cells (per-colour decided, undecided at 0.4) and arcs (sectors when filled); vitest covers them; e2e scenario 16 `regions` green on CI 47316495750; CAS-746 done. Summary: Plots that fill regions now draw in the app: inequality and implicit plots show their solid and faded cells, density plots their coloured cells, areas their filled polygons, and pie charts their sectors with labels. A test gallery of eleven region and statistics commands runs on CI, checks what is handed to the plotting library for each, and photographs them and the large graph view. | commit: 8586b489 | tasks/T4.md | logs/T4.md
- T5 — pan and zoom re-sample through cas/plot, debounced, stale answers dropped | Done: the graph view re-samples 2D graphics through cas/plot 300 ms after a zoom or pan, latest answer only, stale/stopped states; vitest + scenario 17 green on CI 47320709805; CAS-747 done. Summary: Zooming or panning a 2D graph in the large graph view now asks the server for fresh samples once the movement settles, so a zoomed curve stays smooth instead of showing stretched old points. Out-of-date answers are ignored, a graph whose run has been replaced is marked stale, and Stop can cancel a slow re-sample. Plots that cannot be re-sampled, like parametric curves, only move their axes. Unit tests cover the timing and ordering rules, and a CI scenario zooms a 1/x plot and checks the new samples and the kept gap at the pole, with screenshots before and after. | commit: 7da75fea | tasks/T5.md | logs/T5.md
- T6 — 3D: surfaces with holes, space curves, 3D segments and vectors, rotation | Done: figure.ts draws curve3d, segment3d, vector3d (cone heads), 2D items at z=0, scene axes and the quaternion camera; seam camera(); vitest + scenario 18 green on CI 47323974801; CAS-748 done. Summary: 3D results now draw fully in the app: surfaces with their holes left out (shaded when filled, a wire mesh otherwise), space curves broken where they jump, the 3D frame's axes as arrows, and flat 2D items placed in the floor plane. The starting camera follows the plot's settings, and the large graph view rotates and zooms without asking the server for anything. A list of surfaces now shows each in its own visible colour instead of near-black. A CI scenario runs eight 3D commands, checks the holes, the curve pieces and the camera after a rotation, and photographs the rotated view. | commit: - | tasks/T6.md | logs/T6.md
- T7 — export of the graph view to SVG and PNG | Done: the graph view exports its picture to SVG (2D) and PNG (2D and 3D) through a save dialog with the format's filter, written by the Rust command write_bytes; scenario 19 green on CI 47328998708; CAS-749 done. Summary: A graph shown in the large graph view can now be saved as a picture file. Two buttons offer SVG and PNG; a 3D graph offers PNG only, because an SVG of a 3D scene would just wrap a raster image. The save dialog suggests a name and filters by format, and tests replace it with fixed paths so CI can read the files back and check them. The only snag was a picture size with a fraction of a pixel, now rounded. | commit: d8636647 | tasks/T7.md | logs/T7.md
- T8 — `z := 1 +` as one statement with its error, and a ball's radius in cas/run's results (CAS-718, CAS-717) | Done: a statement left open at the end of the text is one skipped output carrying its error; a ball whose radius cuts its digits shows `c ± r` in LaTeX and MathML (cas/run, latex/mathml/export_mathml builtins). Summary: Typing an unfinished last line such as `z := 1 +` used to give two rows in the app's results, one empty and one holding the error; it now gives one row with the error. A ball such as `ball(0.1, 0.01)` used to show only `0.1`; the math the app draws now shows `0.1 ± 0.01`, while ordinary decimal answers print exactly as before. CI and Fuzz are green on the pushed head. | commit: 55f35905 | tasks/T8.md | logs/T8.md
- T9 — app tickets: definition rows, the file name and unsaved mark, the signature tooltip (CAS-714, CAS-715, CAS-716) | Done: null-result rows show their statement's text dimmed; the toolbar and window title carry the file name and an unsaved mark; the signature tooltip opens below the line and marks the active parameter. App job green on 9e887e93. Summary: A definition or a quiet `y := f(3);` line used to give an empty row in the results; it now shows its own text, greyed. The window title and a new toolbar label show the open file's name, with a dot when there are unsaved edits, and saving clears it. The tip that appears while typing a call now sits below the line instead of hiding the line above, and highlights the argument being typed. CI's app job is green; one Rust property test outside this task failed on the same run (see Findings). | commit: 9e887e93 | tasks/T9.md | logs/T9.md
- T10 — CI and Fuzz green on the pushed head, the phase's tickets done, the docs matching | Done: master 93d8c94d pushed; CI 47371712241 (8 jobs, app with 19 scenarios, 34 shots in app-e2e, none failed) and Fuzz 47371712235 (59 jobs) green; every T1 ticket done; app docs and CAS-DOC-62 match the build. Summary: The phase's final check is green: every CI job, the desktop app's screen tests included, and all fuzz targets pass on the pushed head. On the way, three engine bugs turned up and were fixed. A test had found that a block written inside a rule's pattern was misread, and the fuzzer found a matrix decomposition that went wrong on one symmetric-looking matrix and a polynomial power that took over a minute. The app's screen-test step now has more time to spare, and the app's documents describe the graphs and the CI job as they were built. | commit: 93d8c94d | tasks/T10.md | logs/T10.md
- T11 — the developer reviews the app's screenshots | Done: 34 shots of all 19 e2e scenarios from CI 47371712241 (head 93d8c94d) are in .run/2.8/screenshots/, one line per scenario below; fixes wait on the developer's remarks. Summary: The desktop app's screen tests saved 34 screenshots on the final green run. They are downloaded, every one was looked at, and each scenario is described below for the developer. All five carried ticket fixes show correctly. The graphs draw what they should. The visible weak spots are a few layout and range problems, listed as decisions with a recommendation for each. | commit: - | tasks/T11.md | logs/T11.md
- T12 — phase cleanup | Done: `.run/2.8/` checked item by item; nothing in it is still needed outside it, so nothing moved; the close deletes it. Summary: The phase's scratch folder was surveyed (about 290 files, 40 MB). It holds CI and watcher logs, exported tracker pages and tickets, page-edit scripts, screenshots, cookbook drafts and one-off numeric probes. Every cookbook draft is already banked, the tracker holds the final design pages, and the rest is scratch, so the folder can go at the close. | commit: - | tasks/T12.md | logs/T12.md
- T13 — Graph range and plotarea fill fixes from the T11 review | Done: A pole no longer flattens a 2D or 3D graph's automatic window, and plotarea's fill lets its curve show (CAS-755). Remarks c-h are filed as CAS-756 to CAS-761. CI 47391999659 (all 19 e2e specs) and Fuzz 47391999747 are green on ac40e625; CAS-755 done. Summary: When no range is given, the graph's height (or depth in 3D) now comes from the bulk of the computed values. One near-infinite spike can no longer squash the picture: 1/x now shows about -5..5 instead of -370..370, and the 1/(xy) surface about -1.5..1.5 instead of ±6e14. The rule is ours and approximates Xcas, because giac's own code for it was not found. A plotarea fill drawn under a curve is now translucent grey instead of opaque black, so the curve inside stays visible. This departs from Xcas on purpose. The review's other six remarks are tickets: five for 2.9, one for the backlog. | commit: ac40e625 | tasks/T13.md | logs/T13.md

## Decisions that still bind
- T1 — CAS-DOC-62 §13-§19 is the contract for T2-T9; a departure is recorded under Deviations and edited into the page in the same task.
- T2 — GL environment for the app job is lever 1 only (24-bit xvfb screen); levers 2-4 unset (CAS-DOC-62 §18, docs/ops/app.md).
- T2 — CSP connect-src 'self' ipc: http://ipc.localhost; no 'unsafe-eval', no strict bundle (CAS-DOC-62 §13).
- T7 — export's test paths are CAS_APP_PICK_SVG and CAS_APP_PICK_PNG ($RUNNER_TEMP/cas-app/graph.{svg,png} on CI); docs/ops/app.md.
- T8 — a ball shown for people (Balls::Shown) prints `c ± r` in markup when `shown_digits(rel_accuracy_bits) < shown_digits(working_precision)` and it is not exact; r to nearest at 2 significant digits; input form (`print.rs`) unchanged (`0.1`). Contract unchanged (a value text change, CAS-DOC-62 §19).
- T10 — the app job's wdio step runs under `timeout 1200`: 19 scenarios took 606 s (CI 47355365410), 599 s (47358180002) and 598 s (47371712241, the final head) warm, so 900 left about a third; `timeout-minutes: 45` stays (job about 12-13 min warm). docs/ops/app.md, CAS-DOC-62 §9.
- T10 — a construct in a rule's head that binds its own names (lambda, block) lowers in Mode::Value (CAS-688, CAS-751; C0196).
- T13 — the automatic y/z window is made by cas-core (`percentiles`): weighted 10th/90th percentile, widened by half the gap, clamped to min/max, padded 5%; weights = each sample's share of the sampled interval (adaptive), 1 on uniform grids. Our approximation of Xcas's window (R2.8-011); recorded in CAS-DOC-62 §14 and CAS-DOC-63 §2.4.
- T13 — in a 2D graphic that also holds a `curve` or `line` item, a filled polygon fills at 0.4 × style opacity with its outline at full colour. Bars, pie sectors and lone polygons stay opaque. This departs from Xcas (R2.8-012) and is recorded in CAS-DOC-62 §14. Claude's ruling on the T13 question, rule A.
-

## Rules proposed
- (none)

## Cookbook entries added
C0188 | Tauri 2 CSP: allow ipc: in connect-src or IPC silently falls back to postMessage | tauri,csp,ipc,app | 2026-12-04 | 2.8/T2 | CAS-744 a0b3ae4c
C0189 | WebGL in WebKitGTK under xvfb on CI: 24-bit screen suffices; renderer string masked | webgl,webkit,xvfb,tauri,ci,plotly,e2e | 2026-12-04 | 2.8/T2 | CAS-744 2db71fe8
C0190 | Which cas commands yield each 2D graphic item kind (app e2e fixtures) | app,e2e,plot,graphics,fixture,plotly | 2026-12-04 | 2.8/T3 | CAS-745 663dfe10
C0191 | Which cas commands yield cells, arc and filled polygons (app region fixtures) | app,e2e,plot,graphics,fixture,cells,arc | 2026-12-04 | 2.8/T4 | CAS-746 T4.c1
C0192 | Debounced cas/plot re-sampling of a Plotly zoom: controller apart, echo ignored, seam zoom | app,plotly,debounce,resample,vitest,e2e,webdriver | 2026-12-04 | 2.8/T5 | CAS-747 7da75fea
C0193 | Plotly 3D in the app: cone arrowheads, quaternion camera, live camera via seam | app,plotly,3d,cone,camera,quaternion,e2e,webdriver | 2026-12-04 | 2.8/T6 | CAS-748 0c5d702a
C0194 | Plotly toImage: round a fractional _fullLayout size before export | plotly,export,png,app,e2e | 2026-12-04 | 2.8/T7 | CI 47326856354 IHDR 727 vs 727.21875
C0195 | A new head in markup's giac tree reaches three printers: engine and mathml/convert | markup,mathml,latex,printer,lowering,cas-lang | 2026-12-04 | 2.8/T8 | T8.c1 CAS-717
C0196 | A binding construct in a rule's head leaves Mode::Parameters (lambda, block) | cas-lang,lowering,rules,proptest,symbols | 2026-12-04 | 2.8/T10 | CI 47355365410 props.rs, CAS-751
C0197 | Polynomial power: a size bound is no time bound; bound the last squaring's work | fuzz,timeout,limits,polynomial,power,karatsuba,cas-core | 2026-12-04 | 2.8/T10 | Fuzz 47360715108 rewrite, T10.c2 9ee57804 CAS-753
C0198 | Inverse iteration: start from the shifted inverse's largest column, not a fixed vector | eigenvectors,inverse-iteration,schur,balls,krawczyk,fuzz,cas-core | 2026-12-04 | 2.8/T10 | Fuzz 47360715108 decompositions_three, T10.c1 226a6316 CAS-752
C0199 | Plot window: weight adaptive samples by interval share before taking percentiles | plot,window,percentile,pole,adaptive,range | 2026-12-04 | 2.8/T13 | T13.c2 ac40e625 CAS-755

## Research
R2.8-001 | plan | app frontend as built: types, cas.ts wrappers, results rows, layout, files, editor, test hooks, deps (2.8 plan Interfaces) | app,typescript,results,katex,e2e,wdio,vitest,codemirror,interfaces | retriever-code | 2026-12-03 | 25 lines
R2.8-002 | plan | server facts for CAS-714, CAS-717, CAS-718, CAS-728: statement split, MathmlKind and mfenced sites, ball printing, null results (2.8 plan) | cas-lang,cas-lsp,session,parser,mathml,mathml-core,ball,run,tickets | retriever-code | 2026-12-03 | 42 lines
R2.8-003 | plan | cas-lsp graphics wire as built: JSON kinds and style, view, caps, cas/plot params and stale rules, resample arms, cas/run record (2.8 plan Interfaces) | cas-lsp,graphics,json,cas-plot,resample,stale,style,view,interfaces | retriever-code | 2026-12-03 | 30 lines
R2.8-004 | phase 2.8 plan, ## Interfaces, ## Risks, first task (plot library choice, WebGL under xvfb on Mesa) | Desktop app shell, CI job and docs as built, for phase 2.8 plotting | app, tauri, csp, capabilities, ci, wdio, xvfb, webgl, export, screenshots | retriever-code | 2026-12-03 | 127 lines
R2.8-005 | phase 2.8 plan ## Context, ## Rationale, ## Risks and task sizing (desktop app graphs) | Phase 2.5 to 2.7: lessons, CI time and sizes that bind the phase 2.8 plan | app, tauri, webdriver, xvfb, ci, plotting, graphics, mathml, katex, codemirror, phase-2.8 | retriever-digest | 2026-12-03 | 80 lines
R2.8-006 | phase 2.8 plan (Desktop app II: graphs), ## Context and ## Interfaces | Plotting client contract and desktop app page, for phase 2.8 Context and Interfaces | plotting, cas-plot, json-contract, desktop-app, 2.8 | retriever-digest | 2026-12-03 | 65 lines
R2.8-007 | phase 2.8 plan, first task (settle plotting library); feeds the Risks section | JS plotting library for Tauri 2 / WebKitGTK (as of 2026-12-03) | plotting, plotly, uplot, three.js, echarts, webkitgtk, tauri2, export, webgl, research | retriever-web | 2026-12-03 | 67 lines
R2.8-008 | choose/pin plotting lib for Tauri 2 app (WebKitGTK CSP default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:) | Plotly.js 4.3.1 partial bundles, CSP, and lazy loading | plotly, bundles, csp, tauri, webkitgtk | retriever-web | 2026-12-04 | 56 lines
R2.8-009 | Plotly.js behaviour facts for Tauri 2 / WebKitGTK graph view (events, config, toImage, 3D camera, trace rules) | Plotly.js 3.0 behaviour facts for graph view (events, config, toImage, 3D, traces) | plotly, plotly.js, relayout, toImage, gl3d, mesh3d, scatter, annotations, research | retriever-web | 2026-12-04 | 59 lines
R2.8-010 | giac/Xcas 2D axes codes (show_axes 0-4) and 3D default quaternion, for desktop renderer parity | giac axes codes 2-4 and Graph3d starting quaternion | giac, xcas, graph, axes, show_axes, gl_quaternion, graph3d, partial | retriever-web | 2026-12-04 | 39 lines
R2.8-011 | giac automatic y/z range for plots (autoscaleminmax, fullview) | giac autoscaleminmax: automatic y/z range computation (NOT FOUND in plot.cc) | giac, xcas, plot, autoscale, research | retriever-web | 2026-12-04 | 31 lines
R2.8-012 | how giac/Xcas draws a filled 2D polygon (bit 30 fill, plotarea) and whether the curve stays visible | Xcas/giac filled polygon (plotarea) drawing: fill colour, opacity, outline order | giac, xcas, plotarea, polygon, fill, fltk, rendering | retriever-web | 2026-12-04 | 41 lines

## Audit
- seed: median 30k, max 31k, n=13 (phase 2.8)
- previous phase 2.7: median 30k, growth -0.6%
- CLAUDE.md: 1109 bytes (-81)
- .claude/skills/pa-external-agents/SKILL.md: 11144 bytes (unchanged)
- .claude/skills/pa-planning/SKILL.md: 8419 bytes (unchanged)
- .claude/skills/project-architect/SKILL.md: 13748 bytes (unchanged)
- .claude-state/memory/MEMORY.md: 53 bytes (unchanged)
- HOW_WE_WORK.md: 9915 bytes
- cookbook/INDEX.md: 35738 bytes
- rules/INDEX.md: 4107 bytes
### Carry audit — phase 2.8 (2026-12-04T08:43:49Z → open UTC, 1 sessions, 1149 requests)

| file (read) | chars | n |
|---|---|---|
| plot.rs | 224.2k | 46 |
| plot.rs | 188.1k | 31 |
| figure.ts | 182.6k | 31 |
| graphs.ts | 112.4k | 14 |
| options.rs | 98.6k | 20 |
| graphic.rs | 77.7k | 19 |
| lsp.rs | 77.0k | 8 |
| toolu_01FHTxSMmiSGzrfRHZFUYoh5.txt | 65.9k | 3 |
| GENERATION_PLAN.md | 63.4k | 5 |
| PHASE_PLAN.md | 63.2k | 9 |
| file (write) | chars | n |
|---|---|---|
| new_sections.md | 30.2k | 1 |
| figure.ts | 17.5k | 5 |
| graphs.ts | 11.5k | 1 |
| regions.e2e.ts | 10.4k | 1 |
| graphics.rs | 10.2k | 1 |
| graphs-2d.e2e.ts | 9.1k | 2 |
| retriever-digest-plan27-rationale-tasks-decides.md | 9.0k | 1 |
| resample.e2e.ts | 8.9k | 2 |
| result kind | chars | n |
|---|---|---|
| Read | 3.8M | 1071 |
| bash other | 1.8M | 783 |
| Grep | 1.4M | 557 |
| tools/plan_edit.py | 227.4k | 24 |
| other | 126.2k | 247 |
| Glob | 68.6k | 66 |
| tools/outline.py | 44.4k | 18 |
| tools/card.py | 31.2k | 4 |
| Agent | 25.6k | 25 |
| run.sh | 18.7k | 45 |
- whole reads over 20.0k: 0
- seed floor: retriever-code 5,948 (n 58, prev 5,948) · retriever-digest 5,933 (n 19, prev 5,933) · retriever-web 4,451 (n 18, prev 4,451)
- outline credit: 16 outlines · 6 followed by a ranged read · 158.9k chars credited
- warm pings: 11 pings over 2 runs, 3 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $0.2478 + relay $0.0000 + re-arm $0.0000 = $0.2478 vs rewrites replaced $2.2221, cheaper than one rewrite: yes, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 534, relay 0, re-arm 24, other 0, relay cost $0.0000
- retriever re-asks: 5 of 9 retriever briefs repeat a lookup of the same run
- noise: 32 lines 2.2k chars — No such file or directory: 15 lines/1.2k, usage: : 17 lines/941
- price: read $0.20/Mtok · 1h write $7.85/Mtok · output $19.62/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 6625 chars, 1149 requests (prev 12326 chars, 1528 requests, growth -46.2%)
- candidate: audit_tool_source_prefix (ratified)
- flag: 2 whole-plan reads by pa-expert

## Agent runs
- - | pa-claude | partner | claude-opus-5-5 | medium | ctx 130k | $2.932 | saved $3.22 | completed | parent d0fd883b
- T12 | pa-claude | partner | claude-opus-5-5 | medium | ctx 137k | $2.067 | saved - | completed | parent d0fd883b
- T1 | pa-expert | expert | claude-opus-5-5 | medium | ctx 199k | $3.984 | saved $0.43 | completed | parent d0fd883b
- T1 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 29k | $0.010 | saved - | completed | parent ace247b5
- T1 | retriever-digest | retriever | claude-haiku-5-5 | medium | ctx 22k | $0.006 | saved - | completed | parent ace247b5
- T1 | retriever-web | retriever | claude-haiku-5-5 | medium | ctx 23k | $0.009 | saved - | completed | parent ace247b5
- T1 | retriever-web | retriever | claude-haiku-5-5 | medium | ctx 29k | $0.011 | saved - | completed | parent ace247b5
- T1 | retriever-web | retriever | claude-haiku-5-5 | medium | ctx 26k | $0.010 | saved - | completed | parent ace247b5
- T2 | pa-expert | expert | claude-opus-5-5 | medium | ctx 115k | $2.394 | saved $3.71 | completed | parent d0fd883b
- T2 | pa-coder | coder | claude-opus-5-5 | medium | ctx 99k | $1.712 | saved - | completed | parent a3b8ead1
- T3 | pa-expert | expert | claude-opus-5-5 | medium | ctx 99k | $1.595 | saved $3.89 | completed | parent d0fd883b
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 137k | $2.580 | saved $0.76 | completed | parent a4196350
- T3 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 43k | $0.013 | saved - | completed | parent ae57e213
- T4 | pa-expert | expert | claude-opus-5-5 | medium | ctx 81k | $1.132 | saved $1.27 | completed | parent d0fd883b
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 106k | $1.717 | saved - | completed | parent a0fb2dd8
- T5 | pa-expert | expert | claude-opus-5-5 | medium | ctx 94k | $1.481 | saved $0.28 | completed | parent d0fd883b
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 103k | $1.733 | saved - | completed | parent a1b7ccd9
- T6 | pa-expert | expert | claude-opus-5-5 | medium | ctx 117k | $1.949 | saved $0.11 | completed | parent d0fd883b
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 89k | $1.391 | saved - | completed | parent ad038782
- T7 | pa-expert | expert | claude-opus-5-5 | medium | ctx 100k | $1.714 | saved - | completed | parent d0fd883b
- T7 | pa-coder | coder | claude-opus-5-5 | medium | ctx 53k | $0.725 | saved - | completed | parent aa1dcd60
- T8 | pa-expert | expert | claude-opus-5-5 | medium | ctx 124k | $2.815 | saved $1.27 | completed | parent d0fd883b
- T8 | pa-coder | coder | claude-opus-5-5 | medium | ctx 102k | $1.764 | saved - | completed | parent a6949374
- T8 | pa-coder | coder | claude-opus-5-5 | medium | ctx 64k | $0.862 | saved - | completed | parent a6949374
- T9 | pa-expert | expert | claude-opus-5-5 | medium | ctx 95k | $1.617 | saved $0.50 | completed | parent d0fd883b
- T9 | pa-coder | coder | claude-opus-5-5 | medium | ctx 95k | $1.617 | saved - | completed | parent aba8955a
- T10 | pa-expert | expert | claude-opus-5-5 | medium | ctx 139k | $3.046 | saved $0.86 | completed | parent d0fd883b
- T10 | pa-coder | coder | claude-opus-5-5 | medium | ctx 127k | $2.441 | saved - | completed | parent a342d2d7
- T10 | pa-coder | coder | claude-opus-5-5 | medium | ctx 71k | $1.240 | saved - | completed | parent a342d2d7
- T11 | pa-expert | expert | claude-opus-5-5 | medium | ctx 106k | $1.279 | saved $0.09 | completed | parent d0fd883b
- T13 | pa-expert | expert | claude-opus-5-5 | medium | ctx 146k | $3.377 | saved $2.01 | completed | parent d0fd883b
- T13 | retriever-web | retriever | claude-haiku-5-5 | medium | ctx 19k | $0.007 | saved - | completed | parent a44f8e3a
- T13 | retriever-web | retriever | claude-haiku-5-5 | medium | ctx 26k | $0.009 | saved - | completed | parent a44f8e3a
- T13 | pa-coder | coder | claude-opus-5-5 | medium | ctx 55k | $0.704 | saved - | completed | parent a44f8e3a
- T13 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 43k | $0.015 | saved - | completed | parent a98aec16
- T13 | pa-coder | coder | claude-opus-5-5 | medium | ctx 98k | $1.765 | saved - | completed | parent a44f8e3a
- T12 | pa-expert | expert | claude-opus-5-5 | medium | ctx 50k | $0.488 | saved $0.08 | completed | parent d0fd883b

## Discussions
- (none)

## Deferred
- from T13: fresh shots in .run/2.8/t13/shots (CI 47391999659); T12's cleanup also removes .run/2.8/t13. (unconsumed)

## Changes
- 2026-12-04 router: T1 next -> done
- 2026-12-04 router: T2 next -> done
- 2026-12-04 router: T3 next -> done
- 2026-12-04 router: T4 next -> done
- 2026-12-04 router: T5 next -> done
- 2026-12-04 router: T6 next -> done
- 2026-12-04 router: T7 next -> done
- 2026-12-04 router: T8 next -> done
- 2026-12-04 router: T9 next -> done
- 2026-12-04 router: T10 next -> done
- 2026-12-04 planner: added T13 — Graph range and plotarea fill fixes from the T11 review
- 2026-12-04 router: T11: remarks a and b are fixed in 2.8 by T13 under a new Desktop app ticket; c, d, e, f and h become Desktop app tickets for 2.9 and g a backlog ticket, filed by T13. T13 runs before T12, the cleanup.
- 2026-12-04 router: T11 next -> done
- 2026-12-04 router: T13 queued -> next
- 2026-12-04 router: T13: fix b uses rule A. In a 2D graphic that also draws curves or lines, a filled polygon fills at its style colour times 0.4 opacity, the undecided-cell alpha, with its outline at full colour. Bars, pie sectors and polygons alone in their graphic stay opaque. CAS-DOC-62 records it as a departure from Xcas, which fills opaque.
- 2026-12-04 router: T13 next -> done
- 2026-12-04 router: T12 next -> done

## Plain-English Recap
Phase 2.8, Desktop app II: graphs, closed on the developer's yes. Final code head ac40e625: CI 47391999659 green (8 jobs, app job with 19 e2e scenarios) and Fuzz 47391999747 green (59 jobs); the earlier gate on 93d8c94d (CI 47371712241, Fuzz 47371712235) was also green. Design page CAS-DOC-62 (Lific draft) gained §13-19. Tickets done: CAS-714 to 718, CAS-744 to 749, CAS-751 to 753, CAS-755.

Built in app/:
- T1, T2: Plotly.js 4.3.1 (plotly.js-gl3d-dist-min), loaded the first time a result holds a graphic. uPlot with three.js was rejected. The CSP gains blob: in img-src, and connect-src gains ipc: (C0188). WebGL works under xvfb at 24-bit (llvmpipe, C0189). The test seam is window.casGraphs.
- T3: 2D curves with breaks, points, segments, infinite lines, vectors, text, styles, legends and axes.
- T4: polygons, cells (undecided cells at 0.4 opacity) and pie arcs.
- T5: cas/plot re-sampling in resample.ts. It sends 300 ms after the last change, drops late answers, marks the graph stale on -32801 and stopped on -32800, and sends nothing for 3D.
- T6: surfaces with holes, space curves, cone arrows, the quaternion camera and client-side rotation.
- T7: SVG and PNG export (3D is PNG only) through the Rust command write_bytes.
- T8: CAS-718, where a trailing incomplete statement is one skipped statement carrying its error, and CAS-717, where a ball prints c ± r in LaTeX and MathML.
- T9: CAS-714, a definition row shows its own text dimmed; CAS-715, the file name and an unsaved mark; CAS-716, our own signature tooltip below the line, marking the active parameter.
- T13, from the T11 screenshot review: the automatic window is the 10th to 90th percentile in cas-core's percentiles helper, weighted by interval share (C0199). A fill beside a curve is drawn at 0.4 opacity (rule A), a recorded departure from Xcas.

Fixes: CAS-751 (begin…end in a rule head lowers as a value), CAS-752 (eigenpair inverse iteration starts from the largest column of the shifted inverse), CAS-753 (Expand's power squaring is bounded). The wdio step timeout went from 900 to 1200 s.

Open: CAS-756 to 759 and CAS-761 go to 2.9 (from the screenshot review); CAS-760 and CAS-754 stay in the backlog. CAS-728 stays in the backlog and KaTeX stays. A possible R74 breach: in T10, a coder ran one local timing program. Complex balls print without a radius, and giac's mathml() text fallback prints pm(0.1,0.01). CAS-719 is recommended for 2.9. CAS-DOC-57 to 63 are drafts. The developer's files are untouched.
