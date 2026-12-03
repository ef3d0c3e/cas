# PhaseEnd — Phase 2.7: Plotting II: statistics plots and 3D (implements Gen 2.7)
Approved: 2026-12-02 | Closed: 2026-12-03 | Planner: claude-opus-5-5/medium | Tasks: 10 done, 0 superseded

## Milestone
Milestone: giac's statistics plots and its 3D surface and space-curve commands run under their giac names and return graphic objects that cas/run sends and cas/plot re-samples over a 3D window, each with an oracle test or a recorded departure and a fuzz entry; CI and Fuzz pass on the pushed head and the tickets are done (`gh run list --branch master --limit 2`).
Confirmed by the developer at the close.

## Tasks
- T1 — CAS-DOC-63 extended for statistics plots and 3D, the ledger's out list and the phase's tickets | Done: CAS-DOC-63 settles (a)-(i) for 2.7 in new §13-§16 and 2.7 parts of §1, §5-§12; tickets CAS-734..740 filed; bucket note and probes in place. Summary: The plotting design page now says how 3D and statistics plots work before anyone builds them. Surfaces are grids of 3D points sampled exactly as giac samples them, with holes where the function is undefined, infinite or jumps. Space curves reuse the 2D curve sampler. Pie slices are exact arcs, and the statistics plots copy giac's layouts, except where our own statistics rules differ. The page also says what the app will receive and why that stays compatible, and lists every 2.7 entry and every entry left out of generation 2 with its reason. | commit: - | tasks/T1.md | logs/T1.md
- T2 — histogram, bar_plot and pie over the statistics natives | Done: histogram, bar_plot (barplot) and pie run as giac lays them out, with oracle rows against giac (pie against camembert); CI 46992315003 and Fuzz 46992315001 green on fdbb2a84; CAS-734 done. Summary: Three statistics plots now exist: histograms in every form giac accepts, bar charts and pie charts. Each draws the same bars, edges, labels and colours as giac, and the tests compare ours with giac's answers item by item. Pie slices are true arcs. cumulated_frequencies keeps answering data, as the design page says. | commit: fdbb2a84 | tasks/T2.md | logs/T2.md
- T3 — boxwhisker, scatterplot, polygonplot, polygonscatterplot, batons and plotcdf | Done: boxwhisker, scatterplot, polygonplot, polygonscatterplot, batons, plotcdf (cdfplot) run under giac's names with oracle rows and recorded departures; CI 47018956299 and Fuzz 47018956344 green on 43f10b0f; CAS-735, CAS-741 done. Summary: Six more statistics plots now exist: box-and-whisker plots, scatter plots, polygon plots, stick plots and cumulative distribution plots. Each copies giac's layout, and the tests compare ours with giac's answers item by item. The box plots use our own median rule, so the median line sits at 2.1 where giac draws 2.0. That difference and the others are recorded on the design page. The new names changed how old fuzz inputs decode, which exposed a slow path in the Chebyshev-style polynomials. It is now bounded by a budget. | commit: 43f10b0f | tasks/T3.md | logs/T3.md
- T4 — the six regression plots over 1.7's fits | Done: linear, exponential, logarithmic, power, polynomial and logistic regression plots run under giac's names with oracle, departure and legend rows; CI 47034581465 and Fuzz 47034581588 green on 9f9ded57; CAS-736 done. Summary: The six regression plots now exist. Each draws the data points, except the polynomial and logistic plots, which draw none, as giac does. Each then draws the fitted line or curve, computed by our own regression commands, on the same range and with the same 401 steps giac uses. The tests compare ours with giac's answers point by point. Where giac answers nonsense on unsuitable data, ours refuses, and those cases are recorded on the design page. | commit: 9f9ded57 | tasks/T4.md | logs/T4.md
- T5 — the 3D object and surfaces: plot3d and plotfunc of two variables | Done: GraphicSurface, plot3d (function and [X,Y,Z](u,v) forms) and plotfunc(f,[x,y]) sample on giac's f64 grids with enclosure holes; gl_z in the view; graphic.rs reads and resamples surfaces; oracle rows and departures; CI 47045276152 and Fuzz 47045276208 (59 jobs) green on d7da9907; CAS-737 done. Summary: Plots of functions of two variables now work. A surface is a grid of 3D points, made exactly as giac makes its grid, so our points match giac's one by one. Where the function is undefined, infinite, complex or jumps, the surface gets holes, decided by interval arithmetic under a fixed budget per call. The window gains a z range, and the client-side reader knows surfaces, ready for the server to send them in T8. | commit: - | tasks/T5.md | logs/T5.md
- T6 — space curves, parametric surfaces and the 3D frame commands | Done: plotparam/plot3d space curves (GraphicCurve3D), plotparam surfaces, frame_3d and Ox/Oy/Oz_3d_unit_vector (GraphicSegment3D, GraphicVector3D); oracle rows and departures; CI 47062319953 and Fuzz 47062319777 (59 jobs) green on b00f23ee; CAS-738 done. Summary: Parametric curves now have a 3D form: a list of three coordinate functions of one parameter draws a space curve, broken where any coordinate jumps. The same list over two parameters draws a parametric surface on giac's own grid. The 3D frame and unit-vector commands answer giac's axes, with giac's colours and legends. Our samples match giac's one by one wherever giac's sampling is deterministic, and the few places where we sample differently are recorded and checked. | commit: - | tasks/T6.md | logs/T6.md
- T7 — 3D display options on every 3D command | Done: gl_ztick, gl_z_axis_unit/color/name, gl_quaternion, gl_texture read by the one option reader into the view; axis's six-bound form; graphic.rs reads them; 3D attribute oracle sweep, rows and class 5 departures; CI 47090000917 and Fuzz 47090000876 (59 jobs) green on 2e20d32a; CAS-739, CAS-742, CAS-743 done. Summary: Every 3D plot now takes giac's 3D display options: the z axis's tick, unit, colour and name, the camera quaternion and a texture file. They are kept in the graphic's view, ready for the app to use, while the colours, widths, filling and legends that 2D plots take already reach surfaces and space curves. The oracle now checks every attribute option on a space curve and a surface against giac, word by word. Where giac drops an option or keeps it outside the object, ours keeps it, and the tests record that. | commit: - | tasks/T7.md | logs/T7.md
- T8 — statistics and 3D graphics on the wire: new JSON kinds, the view's z and cas/plot's 3D window | Done: cas/run's graphics JSON carries surfaces, space curves, 3D segments and vectors, pie's arcs and the view's z fields; cas/plot takes window.z; CI 47111051411 and Fuzz 47111051448 (59 jobs) green on 8b76a6d5; CAS-740 done. Summary: The language server now sends 3D plots and pie charts to editors. A surface travels as a grid of 3D points with its holes, a space curve as runs of 3D points, and a pie slice as an exact arc. The graph's z range and its 3D display settings travel too. Zooming a 3D graph accepts a z range, which only changes what is shown. Old clients keep working, because every addition is a new optional field or a new item kind. | commit: - | tasks/T8.md | logs/T8.md
- T9 — CI and Fuzz green on the pushed head, the phase's tickets done | Done: master head fa4a2548 pushed; CI 47126629159 (8 jobs) and Fuzz 47126629158 (59 jobs, plot included) green; CAS-734..740 done; docs and CAS-DOC-63 §10 match 2.7; lang_session INITED traced to ball powers (CAS-719). Summary: The phase's final gate passed. Every CI job and every fuzz target ran green on the last pushed commit, and all seven of the phase's tickets are closed. The design page, the READMEs and the gap ledger's out-of-generation list now match what was built, each built entry naming its oracle test. The language-session fuzzer's start-up has grown to about 11 minutes, longer than its whole fuzzing time. A timing replay showed the cost comes from old power-of-ball inputs in its cached corpus, not from any plot command, so the fix stays on the existing backlog ticket. | commit: - | tasks/T9.md | logs/T9.md
- T10 — phase cleanup | Done: everything the project needs from .run/2.7/ is in the repo; the rest is scratch the close deletes. Summary: The phase's scratch folder was checked item by item against the repo. One giac probe that the plot tests cite (T2's histogram, bar chart and pie inputs) was still only in scratch; it now lives with the other plot probes, and the test comment and probe README point at it. Everything else was already moved, banked in the cookbook, held by Lific, re-fetchable, or plain scratch. | commit: - | tasks/T10.md | logs/T10.md

## Decisions that still bind
- T1 — CAS-DOC-63 is 2.7's contract for T2-T8; a departure is recorded under Deviations and edited into the page in the same task. Fetch with `lific page get CAS-DOC-63 --backend http --json` into .run/2.7/ and read by range (83.8k chars); upload through a script (argv, not cat: read guard).
- T1 — §8's reading: new `items[].kind` values, new optional fields and methods are additive under version 1; clients skip unknown kinds. No bump in 2.7; app/src/cas.ts unchanged.
- T2 — `GraphicArc[attr, legend, centre, radius, a0, a1]` (radius 1.0, angles f64 of exact 2*pi*cum/S); graphic.rs and the JSON do not read it yet (T8): a pie in cas/run gives graphics null until then.
- T3 — boxwhisker draws our quartiles (class 7); series layout c_k = ymax-(2k+1)(ymax-ymin)/(2n), s=(ymax-ymin)/(4n), point on the first series only, vertical word 503316480, colour adds a filled box copy (CAS-DOC-63 §15.4).
- T3 — plotcdf of a continuous law samples 402 points (401 uniform steps, plot.rs `uniform`) on the support with each infinite end replaced by -5/5; fisher and weibull 0..5 (giac -5..5, class 6).
- T3 — symbolic orthogonal-polynomial recurrences have a per-call terms budget (EXPANDED_TERMS); past it, or when Expand stays at a limit, the call stays unevaluated.
- T4 — the plots take the fit from our regression natives; data with any decimal go to the native all as balls (giac's contagion), points drawn from the exact rows.
- T4 — a given legend= goes on the first point and on the fit (giac); default "". color= sets every item's word.
- T5 — `z = e .. f` is positional (a range on a user symbol after the surface's two variables); only `gl_z` is an option-reader key, since z is a legal plot variable. A given gl_z wins.
- T5 — a list of functions answers a List of Graphic, one surface each, each keeping the whole call as its command (words 56+k).
- T8 — a kept graphic carries a 3D flag taken from its decoded items at run time; window.z reaches resample only for a 3D graphic, where it becomes gl_z replacing any (a 2D graphic ignores it).
- T9 — lang_session's INITED growth in 2.7 is ball powers, not plot natives: no plot code changed; CAS-719 (backlog) carries it.
-

## Rules proposed
- (none)

## Cookbook entries added
C0177 | aide_cas lists aliases libgiac does not register (pie): probe each spelling | giac,alias,aide,oracle,names,plot | 2026-12-02 | 2.7/T1 | stats2.cas:16 pie unevaluated
C0178 | giac statistics plots: histogram, bar_plot, camembert rules from misc.cc | giac,plot,statistics,histogram,oracle,port | 2026-12-03 | 2.7/T2 | T2.c1 fdbb2a84 CAS-734
C0179 | giac boxwhisker, scatter family, batons, plotcdf rules; departure rows against an equivalent giac call | giac,plot,statistics,boxwhisker,plotcdf,oracle,departure | 2026-12-03 | 2.7/T3 | T3.c1 224cd3eb, T3.c2 7e23d792 CAS-735
C0180 | Eval fuzz: verify's integer draws make a symbolic degree large; budget symbolic recurrences | fuzz,timeout,verify,budget,orthogonal,expand,corpus | 2026-12-03 | 2.7/T3 | T3.c3 4da2e022 CAS-741
C0181 | giac regression plots: ranges, legend on point and fit, refusals as departures | giac,plot,statistics,regression,oracle,legend | 2026-12-03 | 2.7/T4 | T4.c1 0de2ba66
C0182 | giac surface grids: xstep/ystep/nstep order, 401->677, accumulated f64 rows | giac,plot,surface,grid,oracle,3d,f64 | 2026-12-03 | 2.7/T5 | T5.c1 77c71408 CAS-737
C0183 | Surface holes by enclosure: cached edges, one interior box, row-major budget per call | plot,surface,enclosure,interval,holes,budget,3d | 2026-12-03 | 2.7/T5 | T5.c2 f429a259 CAS-737
C0184 | giac's printed space curve: the oracle parser puts the trailing undef inside the group | giac,plot,oracle,parser,3d,curve | 2026-12-03 | 2.7/T6 | T6 CAS-738, oracle jobs 144071176096 144076308653
C0185 | giac's attribute word on 3D items: as 2D except list colours on curves, legends, texture | giac,plot,attribute,oracle,3d,probe | 2026-12-03 | 2.7/T7 | T7.c2 07b4a713 CAS-739
C0186 | Plot samples: cap the N fallback's precision per sample (huge windows ran Ziv to its cap) | plot,fuzz,timeout,precision,ziv,sampler | 2026-12-03 | 2.7/T7 | T7.c3 e7dcd672 CAS-743
C0187 | Non-finite numbers in fuzzed JSON requests arrive as null: refuse 'not finite a < b' | fuzz,lsp,serde,json,nan,window | 2026-12-03 | 2.7/T8 | T8.c2 73da0658

## Research
R2.7-001 | phase 2.7 (Plotting II) research, oracle "Context on giac's answers" and "Interfaces for the oracle" | giac 2.0.0.21 3D and statistics plot answers: entry points, forms, defaults | giac, plot3d, plotfunc, plotparam, hypersurface, histogram, moustache, scatterplot, camembert, plotcdf, regression_plot | retriever-code | 2026-12-02 | 144 lines
R2.7-002 | verify a findings list on cas-core 2.6 plot code (gaps a-d) for the phase 2.7 plan (statistics plots and 3D), ## Interfaces | Plot 2.6 code: verified findings and interfaces for phase 2.7 | plot, phase-2.7, phase-2.6, interfaces, cas-core, graphic, verification | retriever-code | 2026-12-02 | 83 lines
R2.7-003 | 2.7 plan, ## Interfaces for the oracle, fuzz and the 3D window in cas/plot | Plot oracle, fuzz, server and app interfaces for 2.7 (Plotting II) | plot, giac-oracle, fuzz, cas-lsp, cas/plot, graphics, nvim, app, cookbook-pin | retriever-code | 2026-12-02 | 61 lines
R2.7-004 | phase 2.7 plan (Plotting II), ## Interfaces and statistics tasks | cas-core statistics natives reusable by the phase 2.7 statistics plots | statistics, plot, frequencies, classes, quartiles, regression, cdf, randvar, en.txt | retriever-code | 2026-12-02 | 69 lines
R2.7-005 | per-entry scope for phase 2.7 plan and the ledger task; statistics plots outside G3, 3D G2 options, out-of-gen-2 entries | Phase 2.7 giac entries (G3 stats, G4 3D, 3D options) and out-of-gen-2 plotting entries | giac, gap-ledger, plotting, phase-2.7, statistics, 3d, out-of-gen-2 | retriever-digest | 2026-12-02 | 144 lines
R2.7-006 | phase 2.7 plan, ## Context, ## Rationale, ## Risks and task sizing. Input: CAS-DOC-63 (Plotting design page, draft), phase-2.6 task summaries T1-T11, PhaseEnd_Phase2.6 (grep only). | Phase 2.6 leftovers for the 2.7 plan (statistics plots, 3D on the graphic object) | phase-2.7, plotting, graphic-object, 3d, statistics, cas-plot, version-contract, oracle, fuzz, hidden-pin, sizing | retriever-digest | 2026-12-02 | 99 lines
R2.7-007 | CAS-DOC-63 2.7 extension (T1) and Lific tickets for T2-T8 | Phase 2.7 PHASE_PLAN: Rationale oracle rules, Risks, T2-T10, Developer decides, Changes | phase-2.7, plan, CAS-DOC-63, oracle, plotting, 3D, statistics, tickets | retriever-digest | 2026-12-02 | 70 lines

## Audit
- seed: median 30k, max 30k, n=10 (phase 2.7)
- previous phase 2.6: median 29k, growth 1.5%
- CLAUDE.md: 1109 bytes (-81)
- .claude/skills/pa-external-agents/SKILL.md: 11144 bytes (unchanged)
- .claude/skills/pa-planning/SKILL.md: 8419 bytes (unchanged)
- .claude/skills/project-architect/SKILL.md: 13748 bytes (unchanged)
- .claude-state/memory/MEMORY.md: 53 bytes (unchanged)
- HOW_WE_WORK.md: 9915 bytes
- cookbook/INDEX.md: 33537 bytes
- rules/INDEX.md: 4107 bytes
### Carry audit — phase 2.7 (2026-12-02T22:36:55Z → open UTC, 1 sessions, 1528 requests)

| file (read) | chars | n |
|---|---|---|
| plot.rs | 375.0k | 58 |
| plot.rs | 264.2k | 42 |
| graphic.rs | 167.2k | 16 |
| options.rs | 96.1k | 14 |
| page.md | 95.8k | 6 |
| lsp.rs | 89.3k | 13 |
| surface.rs | 81.5k | 6 |
| plot.rs | 75.3k | 13 |
| toolu_01FHTxSMmiSGzrfRHZFUYoh5.txt | 65.9k | 3 |
| PHASE_PLAN.md | 65.7k | 9 |
| file (write) | chars | n |
|---|---|---|
| surface.rs | 34.7k | 9 |
| stats.rs | 28.7k | 1 |
| series.rs | 21.1k | 1 |
| plot.rs | 20.8k | 31 |
| retriever-digest-plan27-rationale-tasks-decides.md | 17.9k | 2 |
| plot.rs | 15.9k | 11 |
| fits.rs | 11.1k | 4 |
| graphics.rs | 10.2k | 1 |
| result kind | chars | n |
|---|---|---|
| Read | 3.6M | 817 |
| bash other | 2.8M | 1134 |
| Grep | 1.2M | 497 |
| tools/plan_edit.py | 230.1k | 23 |
| Glob | 63.7k | 58 |
| run.sh | 58.0k | 90 |
| tools/outline.py | 40.7k | 24 |
| tools/card.py | 32.2k | 5 |
| Agent | 24.6k | 24 |
| tools/commit_task.sh | 15.0k | 41 |
- spilled: 6 results, 266.3k chars on disk, 1 read whole
- whole reads over 20.0k: 0
- seed floor: retriever-code 5,942 (n 51, prev 5,942) · retriever-digest 5,954 (n 16, prev 5,954) · retriever-web 4,463 (n 12, prev 4,463)
- outline credit: 27 outlines · 19 followed by a ranged read · 724.8k chars credited
- warm pings: 15 pings over 4 runs, 2 warmed waits over the TTL, rewrites across warmed waits 0, waits past the cap 0, cost: pings $0.3571 + relay $0.0000 + re-arm $0.0000 = $0.3571 vs rewrites replaced $1.3924, cheaper than one rewrite: yes, undelivered 0
- toasts by cause (waiting): question 0, review 0, replan 0, permission 0, input 0, crash 0, idle 0, stop 0, subagent-stop 0, model 0, other 0
- router turns by cause: loop 663, relay 0, re-arm 42, other 0, relay cost $0.0000
- retriever re-asks: 0 of 3 retriever briefs repeat a lookup of the same run
- noise: 36 lines 2.2k chars — No such file or directory: 21 lines/1.5k, usage: : 15 lines/764
- price: read $0.20/Mtok · 1h write $7.97/Mtok · output $19.93/Mtok (phase model mix)
- median requests after a read: 0
- carry/request: 5297 chars, 1528 requests (prev 5370 chars, 2427 requests, growth -1.4%)
- candidate: audit_tool_source_prefix (ratified)
- flag: 1 spilled results read whole
  command: for s in Context Interfaces Cookbook Research; do /usr/bin/python3 tools/plan_ed  reader: pa-expert
- flag: 2 whole-plan reads by pa-expert

## Agent runs
- T3 | pa-claude | partner | claude-opus-5-5 | medium | ctx 150k | $2.256 | saved $8.63 | completed | parent d0fd883b
- T1 | pa-expert | expert | claude-opus-5-5 | medium | ctx 252k | $5.589 | saved - | completed | parent d0fd883b
- T1 | retriever-digest | retriever | claude-haiku-5-5 | medium | ctx 28k | $0.011 | saved - | completed | parent a90bca0a
- T2 | pa-expert | expert | claude-opus-5-5 | medium | ctx 132k | $2.289 | saved $14.99 | completed | parent d0fd883b
- T2 | pa-coder | coder | claude-opus-5-5 | medium | ctx 93k | $1.513 | saved - | completed | parent aeb9bfa5
- T2 | pa-coder | coder | claude-opus-5-5 | medium | ctx 228k | $5.789 | saved - | completed | parent aeb9bfa5
- T3 | pa-expert | expert | claude-opus-5-5 | medium | ctx 145k | $3.398 | saved $11.81 | completed | parent d0fd883b
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 232k | $4.946 | saved - | completed | parent af9c9bb2
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 97k | $1.413 | saved $0.59 | completed | parent af9c9bb2
- T3 | pa-coder | coder | claude-opus-5-5 | medium | ctx 95k | $1.648 | saved - | completed | parent af9c9bb2
- T4 | pa-expert | expert | claude-opus-5-5 | medium | ctx 108k | $1.850 | saved $3.39 | completed | parent d0fd883b
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 203k | $4.854 | saved - | completed | parent a898045b
- T4 | pa-coder | coder | claude-opus-5-5 | medium | ctx 65k | $0.898 | saved - | completed | parent a898045b
- T4 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 31k | $0.010 | saved - | completed | parent a6d49289
- T5 | pa-expert | expert | claude-opus-5-5 | medium | ctx 196k | $5.286 | saved $8.59 | completed | parent d0fd883b
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 148k | $2.786 | saved - | completed | parent af009bc8
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 138k | $2.728 | saved - | completed | parent af009bc8
- T5 | pa-coder | coder | claude-opus-5-5 | medium | ctx 137k | $2.424 | saved - | completed | parent af009bc8
- T6 | pa-expert | expert | claude-opus-5-5 | medium | ctx 157k | $3.505 | saved $4.54 | completed | parent d0fd883b
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 132k | $2.391 | saved - | completed | parent aa30b53c
- T6 | pa-coder | coder | claude-opus-5-5 | medium | ctx 171k | $3.600 | saved $0.31 | completed | parent aa30b53c
- T6 | retriever-code | retriever | claude-haiku-5-5 | medium | ctx 29k | $0.009 | saved - | completed | parent a38ceb6c
- T10 | pa-claude | partner | claude-opus-5-5 | medium | ctx 104k | $1.204 | saved - | completed | parent d0fd883b
- T7 | pa-expert | expert | claude-opus-5-5 | medium | ctx 162k | $3.639 | saved $4.81 | completed | parent d0fd883b
- T7 | pa-coder | coder | claude-opus-5-5 | medium | ctx 71k | $1.113 | saved - | completed | parent a0c5ebc8
- T7 | pa-coder | coder | claude-opus-5-5 | medium | ctx 128k | $2.092 | saved - | completed | parent a0c5ebc8
- T7 | pa-coder | coder | claude-opus-5-5 | medium | ctx 103k | $1.816 | saved - | completed | parent a0c5ebc8
- T8 | pa-expert | expert | claude-opus-5-5 | medium | ctx 134k | $2.499 | saved $0.95 | completed | parent d0fd883b
- T8 | pa-coder | coder | claude-opus-5-5 | medium | ctx 44k | $0.582 | saved - | completed | parent a751a8ef
- T8 | pa-coder | coder | claude-opus-5-5 | medium | ctx 110k | $1.774 | saved - | completed | parent a751a8ef
- T9 | pa-expert | expert | claude-opus-5-5 | medium | ctx 108k | $2.011 | saved $0.51 | completed | parent d0fd883b
- T9 | pa-coder | coder | claude-opus-5-5 | medium | ctx 95k | $1.385 | saved $0.32 | completed | parent a18fb783
- T10 | pa-expert | expert | claude-opus-5-5 | medium | ctx 64k | $0.651 | saved $0.08 | completed | parent d0fd883b

## Discussions
- (none)

## Deferred
- from T10: the close deletes .run/2.7/. (unconsumed)

## Changes
- 2026-12-02 router: T1 next -> done
- 2026-12-03 claude: T2: data-form histogram classes port giac's f64 loop from the class holding the minimum (CAS-DOC-63 §15.1), not classes/frequencies (descriptive.rs:105, :61), since classes refuses classes below the given minimum; clause met as built. T8 serialises GraphicArc (pie's arc kind) in graphic.rs and the JSON.
- 2026-12-03 claude: T2 next -> done — done-when met with the class-loop clarification (Changes line)
- 2026-12-03 router: T3 next -> done
- 2026-12-03 router: T4 next -> done
- 2026-12-03 router: T5 next -> done
- 2026-12-03 router: T6 next -> done
- 2026-12-03 router: T7 next -> done
- 2026-12-03 router: T8 next -> done
- 2026-12-03 router: T9 next -> done
- 2026-12-03 router: T10 next -> done

## Plain-English Recap
Phase 2.7, Plotting II: statistics plots and 3D, closed on the developer's yes. Final gate on fa4a2548: CI 47126629159 green (8 jobs) and Fuzz 47126629158 green (59 jobs). CAS-734 to CAS-743 are done. Design page CAS-DOC-63 (draft) gained §13-§16, and 32 of its 35 entries are built.

Built:
- T2-T4, the statistics plots: histogram, bar_plot and pie, with the exact `GraphicArc` head for pie slices. histogram ports giac's f64 binning loop instead of reusing `classes` (R262). boxwhisker draws our quartiles (departure class 7). Also scatterplot, polygonplot, polygonscatterplot, batons, plotcdf/cdfplot and the six regression plots; their legends are empty unless `legend=` is given, because giac 2.0.0.21 rejects `equation` and `correlation`.
- T5: `GraphicSurface` for plot3d and plotfunc of two variables (surface.rs), on giac's f64 grids (27x27 by default, step 0.1 for plot3d's parametric form). Holes come from the sample, edge and interior enclosure rules, with 32768 enclosures per call. `z=a..b` is read by position; only `gl_z` is an option key.
- T6: `GraphicCurve3D` through plotparam and plot3d's one-parameter form, parametric surfaces, frame_3d and Ox/Oy/Oz_3d_unit_vector.
- T7: 3D view options (gl_ztick, the z axis unit, colour and name, gl_quaternion, gl_texture in the view), and `axis` with six or more bounds is 3D.
- T8: the cas/run JSON kinds surface, curve3d, segment3d, vector3d and arc, the view's z fields, and cas/plot `window.z` (3D graphics only). These are additive under contract version 1, so app/ is unchanged, and a Neovim check 10 was added.

Fuzz fixes:
- CAS-741: a terms budget for the orthogonal-polynomial recurrence.
- CAS-742: plotproba refuses a matrix with empty rows.
- CAS-743: the sampler's numeric fallback is capped at 256 bits.

Out of gen 2 (R261): erase3d, gnuplot and gl_rotation. Probe inputs are in crates/cas-core/proto/plot/. Cookbook C0177-C0187.

Open:
- lang_session INITED is about 667 s (was 435 s) and does no fuzzing after start-up. The cause is ball power chains, not plotting, and the evidence is on CAS-719. Claude recommended planning CAS-719 into 2.9 instead of the backlog.
- CAS-DOC-57 to 63 are drafts.
- The frozen plan's Context still cites .run/2.7/probes/.
- The developer's files are untouched.
