# PhaseEnd — Phase 2.6: Plotting I: the graphic object and 2D plots (implements Gen 2.6)
Approved: 2026-12-01 | Closed: 2026-12-02 | Planner: claude-opus-5-5/medium | Tasks: 11 done, 0 superseded

## Milestone
Milestone: giac's 2D plot commands and their display options run under their giac names and return a graphic object a client can draw and ask to re-sample over a new window, each with an oracle test against giac's sample points or a recorded departure and a fuzz entry; CI and Fuzz pass on the pushed head and the tickets are done (`gh run list --branch master --limit 2`).
Confirmed by the developer at the close.

## Tasks
- T1 — Plotting module, its design page CAS-DOC-63 and the phase's tickets | Done: Lific module Plotting (id 108) exists and the card lists it; CAS-DOC-63 settles (a)-(h) for T3-T9; tickets CAS-720..728 filed; probe inputs in crates/cas-core/proto/plot/. Summary: Plotting now has its contract. The page fixes what a graphic is (an inert expression holding the command that made it, its window and drawing primitives with giac's attribute word), how curves are sampled (giac's steps when given, an adaptive sampler otherwise, breaks decided by interval enclosures), how implicit curves and inequalities are found by subdividing the window, how a graphic prints, the JSON and the re-sample request the app will use in 2.8, and how each row is checked against giac or recorded as a departure. Every 2D entry of the ledger has a row saying which task builds it or why it is out. | commit: - | tasks/T1.md | logs/T1.md
- T2 — Integrate's DiracDelta and piecewise paths refuse nested integrals before evaluating them (R157) | Done: a definite Integrate whose integrand holds Integrate within Integrate leaves at once, before the sifting, piecewise and Piecewise-indicator paths; CAS-720 done; CI 46724374234 and Fuzz 46724373983 green on 878066de. Summary: Three special routes for definite integrals (delta functions, absolute values and steps, and piecewise functions) evaluated parts of the integrand again before the check that stops integrals nested inside integrals, so a deeply nested input cost time doubling with each level. One check now runs before all three. It refuses only what the general route already refused, so no answer is lost, and a single held integral inside still answers. | commit: 878066de | tasks/T2.md | logs/T2.md
- T3 — the graphic object, its sampler, plot/plotfunc/DrawInv, the plot oracle and the plot fuzz target | Done: `Graphic[command, view, items]` and its eight item heads exist; plot, plotfunc (funcplot, DrawFunc, Graph) and DrawInv sample curves as giac steps them or adaptively and split them by interval enclosures; giac oracle rows and departures, a plot fuzz target; CI and Fuzz green on the head; CAS-721 done. Summary: Plotting now produces real graphics. A plot keeps the command that made it, its window and its curves; each curve is a list of runs of sample points, computed as giac computes them when a step is given and adaptively otherwise. Where a curve leaves the reals, has a pole or jumps, interval arithmetic decides where to cut it, so floor and sign are cut at their jumps where giac draws a vertical line. A graphic prints as its command, and LaTeX and MathML refuse it. A test compares our samples with giac's, and a new fuzzer throws random functions, windows and steps at the sampler. | commit: 1a451f00 | tasks/T3.md | logs/T3.md
- T4 — the curve commands: plotparam, plotpolar, plotlist, plotseq, bezier, the line and paper commands, plotwav and plotspectrum | Done: all G1 curve entries T4 owns run under their giac names and aliases, with giac oracle rows or recorded departures, in eval BUILTINS and the plot fuzz target; CI and Fuzz green on 415a1d1b; CAS-722 and CAS-729 done. Summary: Plotting now draws parametric and polar curves, Bézier curves, point lists, cobweb diagrams of sequences, lines and segments, the four kinds of graph paper, and the waveform and power spectrum of a sound clip. Where giac's answer is deterministic we compute it the way giac does, so the oracle compares our items one by one with giac's. Where giac guesses (its jump test), ignores an option, or draws long clips in its own way, we record a departure and check ours instead. A small test fix also stops the partial-fraction sweep from failing on an input giac itself cannot decompose. | commit: 415a1d1b | tasks/T4.md | logs/T4.md
- T5 — display and attribute options for every 2D command: colours, line and point styles, widths, legend, filled, view settings | Done: giac's option words, the display/color/thickness/style/legend options, view settings, step options and unfactored run on every T3/T4 plot command through one reader; rgb, hsv, rgb2hsv, hsv2rgb, rgb2xyz, xyz2rgb, colormap, axis, Ox/Oy_2d_unit_vector, frame_2d and legend run; giac oracle rows and departures; CAS-723 done. Summary: Plots now take giac's display options: colours by name, line widths and styles, point shapes and sizes, filling, label placement, legends, titles, axes and the other view settings. Each option sets the same attribute number giac computes, so the oracle compares the two numbers directly. The colour functions and colormaps are ports of giac's own code, down to how giac rounds its doubles. Where libgiac answers nothing because it lacks Xcas's colour table, ours uses that table and records the departure. | commit: 7cf58c21 | tasks/T5.md | logs/T5.md
- T6 — plotimplicit and plotinequation by interval subdivision | Done: plotimplicit (implicitplot) and plotinequation (inequationplot) run by quadtree interval subdivision on machine balls, imfplot (plotimf) as giac's port; closed-form and departure rows; CI and Fuzz green on dda7bf6c; CAS-724 and CAS-730 done. Summary: Implicit curves and regions of inequalities are now drawn by cutting the window into ever smaller cells and asking interval arithmetic, cell by cell, whether the curve or the region can be there. A region's cells are kept when proven true, dropped when proven false and drawn faded when undecided, so nothing of the set is ever missing from the picture. Curves are traced as short segments in the finest cells where the function changes sign. imfplot draws the stacked components of an empirical mode decomposition exactly as giac does. | commit: - | tasks/T6.md | logs/T6.md
- T7 — plotcontour, plotdensity and plotarea | Done: plotarea (areaplot), plotcontour (contourplot, DrwCtour) and plotdensity (densityplot) run as CAS-DOC-63 §3 says; giac rows and departures; CI and Fuzz green on 7dfb6796; CAS-725, CAS-732, CAS-731 done. Summary: Three more plot commands now work. plotarea shades the area under a curve and, when asked, draws giac's rectangle or trapezoid approximation with its value as the label, matching giac's numbers and points. plotcontour draws several level curves of a function of two variables from one shared interval subdivision, labelled by their level, and plotdensity colours a grid of cells by the function's value on giac's 105-colour ramp. A fuzz timeout showed that the evaluator's self-check re-ran plots hundreds of times, so steps holding a plot are no longer re-checked. | commit: - | tasks/T7.md | logs/T7.md
- T8 — plotfield, plotode and the remaining 2D commands the page builds | Done: plotfield (fieldplot), plotode (odeplot) and plotproba run as CAS-DOC-63 §9-§10 say, with giac rows and departures; CI 46880990889 and Fuzz 46880990943 green on 57c74b85; CAS-726 done. Summary: The last three 2D plot commands now work. plotfield draws a direction field on exactly giac's grid, so its arrows match giac's one by one. plotode draws the solution of a differential equation using our certified ODE integrator, and is checked against known solutions such as e^x, because giac's own answer is broken whenever a range is given. plotproba draws a Markov chain's states and transitions as giac lays them out, with arrows where giac draws arcs. | commit: - | tasks/T8.md | logs/T8.md
- T9 — graphics on the wire: the graphic's JSON in cas/run and the cas/plot re-sample request | Done: cas/run answers a graphic with its JSON (`graphics`, latex/mathml null, capped); cas/plot re-samples a kept graphic over a new window, stale -32801, interrupt -32800; CI 46893530685 and Fuzz 46893530645 green on b6c80227; CAS-727 done. Summary: The language server now sends plots to editors. When a statement produces a graph, the run result carries the graph as data (its window, curves, points, polygons, cells and their colours and line styles) instead of LaTeX or MathML. A new request redraws a graph from the last run over a different window, for zooming, refuses if the document has been run or reset since, and can be stopped like a run. The Neovim check and the fuzzer exercise both. | commit: - | tasks/T9.md | logs/T9.md
- T10 — CI and Fuzz green on the pushed head, the phase's tickets done | Done: final head 9bb20400 pushed; CI 46922013114 (8 jobs) and Fuzz 46922013113 (59 jobs, plot included) green; every T1 ticket done except CAS-728 (backlog); CAS-733 filed and done; docs and CAS-DOC-63 match the build; lang_session's INITED traced, no plot native involved. Summary: The phase's last gate. All the phase's tickets are closed except the planned backlog one, and a fuzz crash left over from T8 was fixed: eigenvalues of a numeric matrix could come back as a number times an exact root of unity instead of a number with an error bound. The top README, the core crate's README and the plotting design page were corrected where they had drifted. The language fuzzer's start-up time has grown since plotting arrived. A timing trace on CI shows that no stored fuzz input reaches a plot command, so plotting is not the cause. The slow inputs are huge powers of numbers with error bounds, which a backlog ticket already covers. | commit: 9bb20400 | tasks/T10.md | logs/T10.md
- T11 — phase cleanup | Done: every scratch probe the repo cites is in crates/cas-core/proto/plot/ (t3c*, t5/); no file in crates/, cookbook/, docs/ops, rules or the card names .run/2.6 any more; the rest of .run/2.6/ is scratch the close deletes. Summary: The phase's scratch folder was sorted. Most of it is CI logs, Lific page drafts, one-off scripts, fetched giac and FLTK sources and fuzz-crash decoders, all of which can be fetched or rebuilt and go with the folder. The giac probe inputs that tests, the oracle README and two cookbook entries cite were still only in scratch; they now sit with the other plot probes in the repo, and every citation points there. | commit: - | tasks/T11.md | logs/T11.md

## Decisions that still bind
- T1 — CAS-DOC-63 is the contract for T3-T9; a departure is recorded under Deviations and edited into the page's section in the same task. Fetch with `lific page get CAS-DOC-63 --backend http --json` into .run/2.6/ and read by range (33.2k chars).
- T3 — the break rule of CAS-DOC-63 §2.3 as edited (hull of end values and an inward-shrunk enclosure; end-jump test; depth-first follow-worse bisection, 8 levels or 24 while wide real, 72 evaluations per interval; shrink test 3/4; two passes per curve: all tops, then follow by rank; budget 4/sample + 64/curve). T4 reuses it for t.
- T3 — an unevaluated Floor/Ceiling/Round/Sign/IntegerPart/FractionalPart/HeavisideTheta applied to a ball is a jump (our trick, module doc).
- T4 — parametric sampling under tstep/nstep is giac's own loop (tstep kept, t += tstep, n+1 samples), not plotfunc's; the list form [x,y] samples coordinates as separate reals, a single z samples a complex value; the break rule runs per coordinate (CAS-DOC-63 §2.1).
- T4 — parametric curves and point lists take their x view by the percentile rule like y (§2.4 edited).
- T5 — option words are inert PROTECTED builtins (symbols) whose value the reader takes from one table; a sum/product of words is giac's integer arithmetic. A symbol keeps `rgb(red)` (a colour) apart from `rgb(1)` (an integer) as giac's _INT_COLOR subtype does.
- T5 — attribute words are non-negative i64 below 2^32 (hidden_name 2147483648; the decoder maps giac's `--2147483648`).
- T5 — `style(word)` (colour.rs) is the one decoder T9 serialises: line "dot" added, point 0 = "cross" (no "none"), opacity (7-p)/7 when filled (CAS-DOC-63 §6 edited).
- T6 — the lattice budget is 16384 evaluations per call (was 32768; CI evidence Fuzz 46819765652: Trace::verify re-ran an undecidable plotinequation at 32 draws per step, 35 s); the oracle rows spend at most 8216. T7's plotcontour/plotdensity share it.
- T6 — a list given to plotimplicit or plotinequation is one item per entry with giac's A+k words (giac draws each inequality of a list separately), never a conjunction.
- T6 — plotinequation's bare expression means f >= 0 (giac plot.cc:14158), an equation f = g there f - g >= 0; its view adds gl_ortho = 1 as giac's.
- T7 — steps holding a plot head or Graphic are formal in Trace::verify (CAS-732); a new plot head joins plot.rs `HEADS`, which feeds both `nested` and `holds_plot`.
- T8 — an integrator called per segment inside a sampling native shares one step budget per call (plot/ode.rs STEP_BUDGET 512, taylor::integrate_within); CAS-DOC-63 §5 names it.
- T9 — clients read graphics only through `cas_core::graphic` (decode and resample rules live in the engine); cas-lsp only formats JSON.
-

## Rules proposed
- (none)

## Cookbook entries added
C0159 | A rustdoc line starting with > is a quote: clippy doc_lazy_continuation | clippy,rustdoc,doc,lint | 2026-12-01 | 2.6/T2 | T2 878066de CAS-720
C0160 | giac plot oracle: forms that ignore steps, uniform defaults, one pnt per run | giac,plot,oracle,probe,decoder | 2026-12-01 | 2.6/T3 | T3.c1 43d6b928, T3.c2 0f6f08be
C0161 | Curve breaks from ball enclosures: unevaluated jump heads, inward-shrunk hull, depth-first shrink test | plot,ball,interval,enclosure,breaks,sampling | 2026-12-01 | 2.6/T3 | T3.c4 af46566c, T3.c5 1119f98e, CI 46736967277 46739915761
C0162 | giac parametric plots: tstep kept, n+1 samples; list vs complex forms; per-coordinate breaks | giac,plot,parametric,tstep,oracle,breaks | 2026-12-02 | 2.6/T4 | T4.c1 67e9f0ad, probes p5 p6
C0163 | giac paper commands: f64 loops whose item counts flip with 1 ulp; port quirks | giac,plot,paper,oracle,f64,ulp | 2026-12-02 | 2.6/T4 | T4.c2 9680cfae
C0164 | giac's plot attribute word: list A+k rule, mask rules, word values | giac,plot,attribute,oracle,probe | 2026-12-02 | 2.6/T5 | T5.c1 0d693c6f CAS-723
C0165 | Hex tables under clippy pedantic: digit groups vs mistyped_literal_suffixes | clippy,pedantic,lint,literal,port | 2026-12-02 | 2.6/T5 | T5.c2 bfec6ff7 CAS-723
C0166 | New builtins with aide examples: re-pin hidden doc examples; MSRV 1.85 has no f64::next_up | cas-lang,docs,aide,builtin,msrv,f64 | 2026-12-02 | 2.6/T6 | T5 7cf58c21, T6.c1 f9957f10
C0167 | Eval fuzz: verify multiplies a native's budget; exact GramSchmidt swell on orthogonal vectors | fuzz,timeout,verify,budget,gramschmidt,svd,exact | 2026-12-02 | 2.6/T6 | T6.c3 e0032f1c dda7bf6c
C0168 | giac plotarea: misc.cc source, methods, %.3g legend, printed polygon forms | giac,plot,oracle,plotarea,decoder | 2026-12-02 | 2.6/T7 | T7.c1 a9fcbfa8
C0169 | Many contour levels from one interval quadtree: level ranges per cell, shared corners | plot,lattice,contour,interval,quadtree,budget | 2026-12-02 | 2.6/T7 | T7.c2 4f7548e2
C0170 | Trace::verify re-runs sampling natives: make plot steps formal (holds_plot), not smaller budgets | fuzz,timeout,verify,trace,plot,budget | 2026-12-02 | 2.6/T7 | T7.c3 7dfb6796 CAS-732
C0174 | Interrupt a cas/plot deterministically: keep an undefined call, define it as a spin in the same run | lsp,thread,test,interrupt,plot,cas-lsp | 2026-12-02 | 2.6/T9 | T9.c2 42108751, CI 46893530685
C0175 | A ball times an exact algebraic stays a product: approximate a numeric input's symbolic fallback | balls,eigenvalues,fuzz,contagion | 2026-12-02 | 2.6/T10 | CAS-733
C0176 | Time a CI-cached fuzz corpus's replay per input: env-gated trace + replay mode | fuzz,inited,replay,timing,corpus,ci,lang_session | 2026-12-02 | 2.6/T10 | replay 46916759767

## Research
R2.6-001 | plan | cas-core surface for a graphic object and 2D plot natives (phase 2.6 Interfaces) | cas-core,plotting,builtins,natives,options,machine-ball,printers,names,fuzz,phase-2.6 | retriever-code | 2026-12-01 | 24 lines
R2.6-002 | phase 2.6 plan, ## Context and ## Interfaces (graphic object structure, oracle comparison) | giac 2.0.0.21 2D plot answer construction map | giac, plot, plotfunc, plotimplicit, plotinequation, attributes, phase-2.6 | retriever-code | 2026-12-01 | 79 lines
R2.6-003 | phase 2.6 plan ## Interfaces (graphic JSON in cas/run, cas/plot, plot fuzz entry) and triage of I6(b) (MathML Core) | Where a graphic result and cas/plot plug into cas-lsp, fuzz, app, and the MathML emitter | cas-lsp, cas/run, cas/plot, fuzz, lang_session, app results, markup, mathml, mfenced, giac oracle, nvim | retriever-code | 2026-12-01 | 94 lines
R2.6-004 | phase 2.6 plan ## Interfaces, triage of R157; oracle tests of 2.6 plot commands | Integrate DiracDelta/piecewise paths vs holds_nested guard; giac oracle test pattern | integrate, CAS-650, holds_nested, is_numeric, giac, oracle, proptest, C0040, C0100 | retriever-code | 2026-12-01 | 60 lines
R2.6-005 | phase 2.6 plan, split and sizing of 2D plot commands and options (brief from parent agent) | Plotting bucket of the giac gap ledger, grouped for phase 2.6 | giac, gap-ledger, plotting, phase-2.6, planning | retriever-code | 2026-12-01 | 138 lines
R2.6-006 | facts from gen 2 reports and 2.4/2.5 recaps for the phase 2.6 plan (Plotting I: graphic object and 2D plots), for ## Context, ## Rationale, ## Risks | Phase 2.6 carry-over: plot commands, cas/run and results pane, fuzz, MathML/KaTeX, open items | phase-2.6, plotting, giac, plotfunc, graphic-object, cas-run, results-pane, katex, mathml-core, fuzz, lang_session, CAS-719, CAS-DOC-62 | retriever-digest | 2026-12-01 | 63 lines
R2.6-007 | adaptive-plot-sampling (plotfunc/plotparam/plotpolar without step; caps; breaks at poles/enclosures) | Adaptive sampling in CAS function/parametric plotters: defaults, stopping rules, caps, and pole breaks | plotting, adaptive-sampling, mathematica, maple, sympy, interval-arithmetic, discontinuities | retriever-web | 2026-12-01 | 52 lines
R2.6-008 | facts for CAS-DOC-63 (plotting design page): graphic object, sampling, implicit plots, printing, JSON, cas/plot, version contract, oracle method | Phase 2.6 plotting design facts: giac plot commands, options, cas/run wire, version contract | phase-2.6, plotting, giac, plot.cc, read_attributs, cas-run, cas-plot, version-contract, mathml-core, oracle | retriever-digest | 2026-12-01 | 112 lines
R2.6-009 | list every G1 (28 entries) and G2 (59 entries) entry of R2.6-005 with aliases, (fr) marks, descriptions, plus G3-G6 names, pixel/interactive/baton notes and ledger lines | G1 and G2 plotting entries of R2.6-005, with all aliases, descriptions and ledger lines | giac, gap-ledger, plotting, phase-2.6, aliases, planning | retriever-digest | 2026-12-01 | 140 lines
R2.6-010 | Phase 2.6 plan, T1 brief (CAS-DOC-63 design page and one ticket per later task): Rationale oracle method and departure classes, T2-T10 done-when, GENERATION_PLAN lines, Risks on T1's page | Phase 2.6 plan inputs for T1: Rationale, T2-T10, GENERATION_PLAN 2.6/2.7, Risks | phase-2.6, plotting, plan, oracle, departures, CAS-DOC-63 | retriever-digest | 2026-12-01 | 94 lines
R2.6-011 | plotimplicit / plotinequation design for a Rust ball-arithmetic CAS (research brief, web) | Tupper 2001 and successors: interval subdivision plotting of f=0 and f<0 | interval-arithmetic, implicit-plotting, tupper, grafeq, graphest, affine-arithmetic, research | retriever-web | 2026-12-01 | 59 lines

## Audit
- seed: median 29k, max 30k, n=11 (phase 2.6)
- previous phase 2.5: median 28k, growth 4.9%
- CLAUDE.md: 1109 bytes (-81)
- .claude/skills/pa-external-agents/SKILL.md: 11144 bytes (unchanged)
- .claude/skills/pa-planning/SKILL.md: 8419 bytes (unchanged)
- .claude/skills/project-architect/SKILL.md: 13748 bytes (unchanged)
- .claude-state/memory/MEMORY.md: 53 bytes (unchanged)
- HOW_WE_WORK.md: 9915 bytes
- cookbook/INDEX.md: 31483 bytes
- rules/INDEX.md: 4107 bytes
### Carry audit — phase 2.6 (2026-12-01T19:01:47Z → open UTC, 1 sessions, 2427 requests)

| file (read) | chars | n |
|---|---|---|
| plot.rs | 435.7k | 52 |
| plot.rs | 244.2k | 31 |
| options.rs | 132.8k | 11 |
| missing_described-2026-11-26.txt | 110.3k | 11 |
| lsp.rs | 101.3k | 7 |
| plot.rs | 86.1k | 12 |
| PHASE_PLAN.md | 77.5k | 12 |
| GENERATION_PLAN.md | 77.3k | 8 |
| plot.cc | 77.1k | 35 |
| implicit.rs | 71.1k | 10 |
| file (write) | chars | n |
|---|---|---|
| plot.rs | 50.8k | 32 |
| plot.rs | 46.3k | 20 |
| colour_template.rs | 32.3k | 1 |
| doc63.md | 31.9k | 1 |
| implicit.rs | 31.1k | 5 |
| graphic.rs | 26.8k | 1 |
| plot.rs | 25.5k | 11 |
| param.rs | 22.2k | 1 |
| result kind | chars | n |
|---|---|---|
| bash other | 3.8M | 1713 |
| Read | 3.5M | 815 |
| Grep | 1.2M | 505 |
| tools/plan_edit.py | 219.3k | 21 |
| run.sh | 117.2k | 158 |
| tools/outline.py | 66.7k | 35 |
| other | 64.1k | 190 |
| Glob | 55.6k | 61 |
| tools/card.py | 54.1k | 7 |
| Agent | 45.2k | 44 |
- spilled: 2 results, 77.5k chars on disk, 0 read whole
- whole reads over 20.0k: 0
- seed floor: retriever-code 5,904 (n 44, prev 5,904) · retriever-digest 5,933 (n 13, prev 5,933) · retriever-web 4,463 (n 12, prev 4,463)
- outline credit: 50 outlines · 24 followed by a ranged read · 658.4k chars credited
- warm pings: 21 pings over 2 runs, 4 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $0.4510 + relay $0.0000 + re-arm $0.0000 = $0.4510 vs rewrites replaced $2.8516, cheaper than one rewrite: yes, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 1044, relay 0, re-arm 48, other 0, relay cost $0.0000
- retriever re-asks: 3 of 14 retriever briefs repeat a lookup of the same run
- noise: 39 lines 2.5k chars — usage: : 24 lines/1.4k, No such file or directory: 15 lines/1.1k
- price: read $0.20/Mtok · 1h write $7.91/Mtok · output $19.78/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 3769 chars, 2427 requests (prev 12819 chars, 832 requests, growth -70.6%)
- candidate: audit_tool_source_prefix (ratified)
- flag: 1 whole-plan reads by pa-expert

## Agent runs
- T5 | pa-claude | partner | claude-opus-5-5 | medium | ctx 117k | $1.939 | saved $4.24 | completed | parent d0fd883b
- T1 | pa-expert | expert | claude-opus-5-5 | medium | ctx 168k | $3.483 | saved $0.50 | completed | parent d0fd883b
- T1 | retriever-digest | retriever | claude-haiku-5-5 | medium | ctx 66k | $0.027 | saved - | completed | parent aead94d2
- T1 | retriever-web | retriever | claude-haiku-5-5 | medium | ctx 25k | $0.009 | saved - | completed | parent aead94d2
- T1 | retriever-digest | retriever | claude-haiku-5-5 | medium | ctx 67k | $0.024 | saved - | completed | parent aead94d2
- T1 | retriever-digest | retriever | claude-haiku-5-5 | medium | ctx 42k | $0.020 | saved - | completed | parent aead94d2
- T1 | retriever-web | retriever | claude-haiku-5-5 | medium | ctx 19k | $0.008 | saved - | completed | parent aead94d2
- T2 | pa-expert | expert | claude-opus-5-5 | medium | ctx 76k | $1.178 | saved - | completed | parent d0fd883b
- T3 | pa-expert | expert | claude-opus-5-5 | medium | ctx 202k | $6.627 | saved $27.07 | completed | parent d0fd883b
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 173k | $3.733 | saved $0.75 | completed | parent acd61bda
- T3 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 26k | $0.008 | saved - | completed | parent a08b7a2b
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 122k | $2.223 | saved - | completed | parent acd61bda
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 75k | $1.186 | saved $0.58 | completed | parent acd61bda
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 70k | $1.045 | saved $1.43 | completed | parent acd61bda
- T3 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 43k | $0.015 | saved - | completed | parent ac13da26
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 89k | $1.573 | saved - | completed | parent acd61bda
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 75k | $0.982 | saved - | completed | parent acd61bda
- T4 | pa-expert | expert | claude-opus-5-5 | medium | ctx 245k | $7.982 | saved $31.66 | completed | parent d0fd883b
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 122k | $2.324 | saved - | completed | parent a69d2775
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 142k | $2.794 | saved $0.12 | completed | parent a69d2775
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 142k | $2.902 | saved $0.16 | completed | parent a69d2775
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 176k | $3.532 | saved - | completed | parent a69d2775
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 62k | $0.769 | saved - | completed | parent a69d2775
- T5 | pa-expert | expert | claude-opus-5-5 | medium | ctx 209k | $5.643 | saved $27.12 | completed | parent d0fd883b
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 185k | $4.007 | saved - | completed | parent a439c2fa
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 252k | $6.546 | saved $0.08 | completed | parent a439c2fa
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 258k | $6.154 | saved $0.03 | completed | parent a439c2fa
- T6 | pa-expert | expert | claude-opus-5-5 | medium | ctx 149k | $3.250 | saved $29.65 | completed | parent d0fd883b
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 222k | $5.135 | saved $1.27 | completed | parent a08742bc
- T6 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 38k | $0.013 | saved - | completed | parent a693fefa
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 149k | $2.959 | saved - | completed | parent a08742bc
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 206k | $5.498 | saved - | completed | parent a08742bc
- T11 | pa-claude | partner | claude-opus-5-5 | medium | ctx 103k | $1.169 | saved - | completed | parent d0fd883b
- T7 | pa-expert | expert | claude-opus-5-5 | medium | ctx 150k | $3.277 | saved $24.41 | completed | parent d0fd883b
- T7 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 34k | $0.012 | saved - | completed | parent a6837975
- T7 | pa-coder | coder | claude-opus-5-5 | medium | ctx 170k | $3.503 | saved - | completed | parent a6837975
- T7 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 12k | $0.003 | saved - | completed | parent a276302a
- T7 | pa-coder | coder | claude-opus-5-5 | medium | ctx 224k | $5.216 | saved $0.53 | completed | parent a6837975
- T7 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 25k | $0.009 | saved - | completed | parent a6fc85d4
- … 16 more: PY ~/.claude/pa3/pa_ledger.py report

## Discussions
- (none)

## Deferred
- from T11: the close deletes .run/2.6/ whole; nothing in it is needed. (unconsumed)

## Changes
- 2026-12-01 router: T1 next -> done
- 2026-12-01 router: T2 next -> done
- 2026-12-02 router: T3 next -> done
- 2026-12-02 router: T4 next -> done
- 2026-12-02 router: T5 next -> done
- 2026-12-02 router: T6 next -> done
- 2026-12-02 router: T7 next -> done
- 2026-12-02 router: T8 next -> done
- 2026-12-02 router: T9 next -> done
- 2026-12-02 router: T10 next -> done
- 2026-12-02 router: T11 next -> done

## Plain-English Recap
Phase 2.6, Plotting I: the graphic object and 2D plots, closed on the developer's yes. Final gate on 9bb20400: CI 46922013114 green (8 jobs) and Fuzz 46922013113 green (59 jobs, new target plot). Lific module Plotting (id 108); design page CAS-DOC-63 (draft). CAS-720 to 727 and CAS-729 to 733 are done; CAS-728 (MathML Core for cas/run, I6(b)) is in the backlog for 2.8. Built: inert Graphic[command, view, items] with item heads; plot/plotfunc/DrawInv with giac's f64 steps when a step option is given, adaptive otherwise, and breaks from interval enclosures (C0161) (T3). 14 curve commands: plotparam, plotpolar, plotlist, plotseq, bezier, Line*, the paper grids, plotwav, plotspectrum (T4). Display options and colour functions: 413 oracle rows, class 5/6 departures (T5). plotimplicit, plotinequation and imfplot by quadtree, with a lattice budget of 16384 evals per call (T6). plotcontour, plotdensity and plotarea (T7). plotfield, plotode and plotproba, with a 512-step Taylor budget per call (T8). cas/run `graphics` field and the cas/plot re-sample request (stale -32801), CAS-DOC-61 §24, contract version 1, app/ unchanged; cas-lsp depends on cas-core (cas_core::graphic) (T9). Nested-Integrate guard on the DiracDelta, Abs/Sign and Piecewise paths (CAS-720, settles R157) (T2). Fuzz fixes: CAS-730 (SVD slowness), CAS-731/732 (Trace::verify skips steps holding a plot), CAS-733 (a ball times an exact root of unity in Eigenvalues); CAS-729 makes the cpartfrac sweep skip inputs giac errors on. Scratch probes moved to crates/cas-core/proto/plot/ (T11). Cookbook C0159 to C0176. Open: T1 marked switch_axes and xyztrange out of gen 2 (they set the global graphic configuration, like R249's pixel commands), reported at the close with no objection; lang_session INITED about 435 s (373-707 s across the phase, one run did no fuzzing), caused by ball powers, not plotting, evidence on CAS-719; 13 pre-2.6 fuzz targets have no fuzz/README row; why the certified eigenvalue path gave up on CAS-733's matrix; CAS-DOC-57 to 63 are drafts; the developer's files (.claude/settings.json, CLAUDE.md, DISCUSSION_INDEX.md, session.tex) are untouched.
