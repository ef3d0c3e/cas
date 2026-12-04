## Recap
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
