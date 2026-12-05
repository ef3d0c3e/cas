// Graphics on the page (CAS-DOC-62 §13, §15, §18): the inline `figure.graphic`
// of each statement with graphics, the graph view `section#graph` (a third column
// of `#panes`) and the `window.casGraphs` test seam, set in every build. Plotly
// is imported on the first graphic, so a document without graphics never loads it.
// Inline 2D is a live static plot; inline 3D is drawn off-screen, taken as a PNG
// and purged, one at a time, so at most one transient WebGL context exists
// besides the graph view's. A zoom or pan of a 2D view re-samples its statement
// through cas/plot (§16, resample.ts). 2.9 T7: inline 3D is 320 px high (2D 220);
// the 3D view shows the hovered point in `#graph-hover`.

import type { PlotlyStatic } from "plotly.js-gl3d-dist-min";
import { clipLines, type Figure, figure, fitCamera } from "./figure";
import { createResampler, type ResampleState, type Target } from "./resample";
import type { Graphic, Pair, PlotResult, PlotWindow, RunResult, ShownResult } from "./types";

const INLINE_HEIGHT_2D = 220;
const INLINE_HEIGHT_3D = 320;

/** The seam WebDriver reads (§18). */
export interface CasGraphs {
  /** What was handed to Plotly, keyed `inline:<line>` and `view`. */
  figures: Record<string, { data: unknown; layout: unknown }>;
  requests: { seq: number; ids: number[]; window: unknown; outcome: string }[];
  /** `<violatedDirective> <blockedURI>` of every `securitypolicyviolation`. */
  csp: string[];
  webgl: { renderer: string | null; colours: number | null };
  /** Fills `webgl` from the graph view's scene; rejects when it has no live WebGL context. */
  prove(): Promise<void>;
  /** `Plotly.relayout` of the graph view (WebDriver cannot reach Plotly): a zoom without the mouse. */
  relayout(update: Record<string, unknown>): Promise<void>;
  /**
   * The graph view's live 3D camera: `layout.scene.camera`, each field missing
   * there read from `_fullLayout.scene.camera`; null when neither has one (2D, closed).
   */
  camera(): { eye: unknown; up: unknown; center: unknown } | null;
}

declare global {
  interface Window {
    casGraphs: CasGraphs;
  }
}

let plotly: Promise<PlotlyStatic> | null = null;

/** Plotly, imported once. The bundle is UMD: vite's CommonJS interop puts it on `default`. */
function loadPlotly(): Promise<PlotlyStatic> {
  plotly ??= import("plotly.js-gl3d-dist-min").then((module) => {
    const m = module as unknown as { default?: PlotlyStatic } & Partial<PlotlyStatic>;
    const found = m.default?.newPlot != null ? m.default : m.newPlot != null ? (m as PlotlyStatic) : null;
    const global = (window as unknown as { Plotly?: PlotlyStatic }).Plotly;
    const lib = found ?? global;
    if (lib == null) throw new Error("Plotly did not load");
    return lib;
  });
  return plotly;
}

/** A statement with graphics: its line (1-based), input and graphics. */
interface Entry {
  line: number;
  input: string;
  /** What the view draws: the run's graphics, re-sampled ones replaced by id (§16). */
  graphics: Graphic[];
  /** The run's own graphics. */
  run: Graphic[];
}

/** What the graph view needs from main.ts. */
export interface GraphsDeps {
  /** cas/plot for the shown document. */
  plot(version: number, ids: number[], window: PlotWindow): Promise<PlotResult>;
  /** A cas/plot went out (true) or the last one answered (false): Stop follows. */
  plotting(out: boolean): void;
  /** Saves the view's image (§17): false when the pick was cancelled. */
  exportImage(dataUrl: string, format: "svg" | "png", line: number): Promise<boolean>;
}

export interface Graphs {
  /** A new run answer (before the results pane shows it): resets the inline drawings, refreshes the view. */
  show(answer: RunResult): void;
  /** The inline `figure.graphic` for the statement at `line`; drawn once it is in the page. */
  inline(line: number, result: ShownResult): HTMLElement;
  /** After Reset: purges everything and closes the view. */
  clear(): void;
  /** A run is pending (true) or answered: no cas/plot meanwhile (§16 Runs). */
  runPending(on: boolean): void;
  /** A cas/plot is out. */
  plotting(): boolean;
  /** Stop while a cas/plot is out: nothing more is sent; main.ts sends cas/interrupt. */
  stop(): void;
}

/** The ids cas/plot may re-sample: the non-null ids, at most 64. */
function keptIds(graphics: Graphic[]): number[] {
  return graphics.flatMap((g) => (!("error" in g) && g.id != null ? [g.id] : [])).slice(0, 64);
}

function sameRanges(a: { x: Pair; y?: Pair }, b: { x: Pair; y?: Pair }): boolean {
  const close = (p: number, q: number): boolean => Math.abs(p - q) <= 1e-9 * Math.max(1, Math.abs(p), Math.abs(q));
  const pair = (p: Pair | undefined, q: Pair | undefined): boolean =>
    p == null || q == null ? p === q : close(p[0], q[0]) && close(p[1], q[1]);
  return pair(a.x, b.x) && pair(a.y, b.y);
}

/** The 2D view's current axis ranges, or null before the first draw. */
function viewRanges(gd: HTMLElement): { x: Pair; y: Pair } | null {
  const full = (gd as unknown as { _fullLayout?: { xaxis?: { range?: number[] }; yaxis?: { range?: number[] } } })
    ._fullLayout;
  const xr = full?.xaxis?.range;
  const yr = full?.yaxis?.range;
  if (xr == null || yr == null) return null;
  return { x: [Number(xr[0]), Number(xr[1])], y: [Number(yr[0]), Number(yr[1])] };
}

export function createGraphs(panes: HTMLElement, deps: GraphsDeps): Graphs {
  const seam: CasGraphs = {
    figures: {},
    requests: [],
    csp: [],
    webgl: { renderer: null, colours: null },
    prove,
    async relayout(update) {
      const p = await loadPlotly();
      await p.relayout(plot, update);
    },
    camera() {
      type Camera = { eye?: unknown; up?: unknown; center?: unknown };
      const gd = plot as unknown as {
        layout?: { scene?: { camera?: Camera } };
        _fullLayout?: { scene?: { camera?: Camera } };
      };
      const own = gd.layout?.scene?.camera;
      const full = gd._fullLayout?.scene?.camera;
      if (own == null && full == null) return null;
      return {
        eye: own?.eye ?? full?.eye ?? null,
        up: own?.up ?? full?.up ?? null,
        center: own?.center ?? full?.center ?? null,
      };
    },
  };
  window.casGraphs = seam;
  document.addEventListener("securitypolicyviolation", (event) => {
    seam.csp.push(`${event.violatedDirective} ${event.blockedURI}`);
  });

  // The graph view.
  const section = document.createElement("section");
  section.id = "graph";
  section.hidden = true;
  const header = document.createElement("header");
  const list = document.createElement("select");
  list.id = "graph-list";
  const note = document.createElement("span");
  note.id = "graph-note";
  const close = document.createElement("button");
  close.id = "graph-close";
  close.type = "button";
  close.textContent = "Close";
  const exportSvg = document.createElement("button");
  exportSvg.id = "export-svg";
  exportSvg.type = "button";
  exportSvg.textContent = "SVG";
  const exportPng = document.createElement("button");
  exportPng.id = "export-png";
  exportPng.type = "button";
  exportPng.textContent = "PNG";
  exportSvg.disabled = true;
  exportPng.disabled = true;
  header.append(list, note, exportSvg, exportPng, close);
  const plot = document.createElement("div");
  plot.className = "plot";
  /** The 3D view's hovered point, over the plot's top-left corner. */
  const hover = document.createElement("span");
  hover.id = "graph-hover";
  hover.hidden = true;
  section.append(header, plot, hover);
  panes.append(section);

  let entries: Entry[] = [];
  /** The view's line, or null when closed or showing nothing. */
  let current: number | null = null;
  /** Bumped by every view draw: a slower earlier draw does not mark a later one drawn. */
  let drawSeq = 0;
  /** The view's figure as last handed to Plotly (2D: re-clipped and re-sampled in place). */
  let viewFig: Figure | null = null;
  /** The view's ranges as the run drew them, and the last window scheduled or applied (§16). */
  let runView: { x: Pair; y: Pair } | null = null;
  let lastWindow: { x: Pair; y: Pair } | null = null;
  const resampler = createResampler({
    plot: (version, ids, window) => deps.plot(version, ids, window),
    setTimeout: (run, ms) => window.setTimeout(run, ms),
    clearTimeout: (handle) => window.clearTimeout(handle as number),
    apply: applyAnswer,
    state: showState,
    record: (request) => seam.requests.push(request),
    out: (out) => deps.plotting(out),
  });
  /** Finished exports, shown in `#graph`'s data-export. */
  let exports = 0;
  /** Inline 2D plots to purge when the run is replaced. */
  let inlinePlots: HTMLElement[] = [];
  // An inline 2D plot has a fixed pixel width; it follows its row when the panes change (the graph view opening).
  const resized = new ResizeObserver((entries) => {
    for (const entry of entries) {
      const box = entry.target as HTMLElement;
      const width = Math.max(Math.round(entry.contentRect.width), 200);
      if (inlinePlots.includes(box) && box.dataset.width !== String(width)) {
        box.dataset.width = String(width);
        void loadPlotly().then((p) => p.relayout(box, { width }));
      }
    }
  });
  /** One inline drawing at a time. */
  let queue: Promise<void> = Promise.resolve();

  function enqueue(task: () => Promise<void>): void {
    queue = queue.then(task).catch(() => {});
  }

  function clearHover(): void {
    hover.textContent = "";
    hover.hidden = true;
  }

  function purgeView(): void {
    clearHover();
    if (plotly == null) return;
    void plotly.then((p) => p.purge(plot)).catch(() => {});
  }

  /** The export buttons: enabled for a drawn, non-empty view (`fig`, else null); 3D has no SVG. */
  function setExportable(fig: Figure | null): void {
    const drawn = fig != null && !fig.empty;
    exportPng.disabled = !drawn;
    exportSvg.disabled = !drawn || fig.is3d;
    if (drawn && fig.is3d) exportSvg.title = "3D graphs export as PNG";
    else exportSvg.removeAttribute("title");
  }

  function hide(): void {
    resampler.cancel();
    clearHover();
    viewFig = null;
    setExportable(null);
    purgeView();
    delete seam.figures.view;
    current = null;
    section.hidden = true;
    section.removeAttribute("data-state");
    panes.classList.remove("graph-open");
  }

  function fillList(): void {
    list.replaceChildren(
      ...entries.map((e) => {
        const option = document.createElement("option");
        option.value = String(e.line);
        const input = e.input.length > 60 ? `${e.input.slice(0, 60)}…` : e.input;
        option.textContent = `line ${e.line}: ${input}`;
        return option;
      }),
    );
  }

  /** Opens the view on `line` (or shows "No graphics" when it has none). */
  function open(line: number | null): void {
    section.hidden = false;
    panes.classList.add("graph-open");
    const entry = entries.find((e) => e.line === line);
    const seq = ++drawSeq;
    section.setAttribute("data-seq", "0");
    resampler.cancel();
    clearHover();
    viewFig = null;
    setExportable(null);
    runView = null;
    lastWindow = null;
    if (entry == null) {
      current = null;
      purgeView();
      delete seam.figures.view;
      note.textContent = "No graphics in this run";
      section.setAttribute("data-state", "empty");
      return;
    }
    current = entry.line;
    list.value = String(entry.line);
    entry.graphics = entry.run;
    const fig = figure(entry.graphics, "view");
    note.textContent = baseNote(fig);
    section.setAttribute("data-state", "pending");
    void (async () => {
      try {
        const p = await loadPlotly();
        if (seq !== drawSeq) return;
        p.purge(plot);
        seam.figures.view = { data: fig.data, layout: fig.layout };
        const gd = await p.newPlot(plot, fig.data, fig.layout, fig.config);
        if (seq !== drawSeq) return;
        viewFig = fig;
        if (!fig.is3d) {
          runView = viewRanges(gd);
          lastWindow = runView;
          gd.on("plotly_relayout", (event) => relayouted(p, gd, seq, entry, event));
        } else {
          await fitView(p, gd, fig);
          if (seq !== drawSeq) return;
          gd.on("plotly_hover", (event) => {
            const point = (event as { points?: Record<string, unknown>[] }).points?.[0];
            if (seq !== drawSeq || point == null) return;
            const num = (v: unknown) => String(Number(Number(v).toPrecision(4)));
            hover.textContent = `(${num(point.x)}, ${num(point.y)}, ${num(point.z)})`;
            hover.hidden = false;
          });
          gd.on("plotly_unhover", () => {
            if (seq === drawSeq) clearHover();
          });
        }
        setExportable(fig);
        section.setAttribute("data-state", fig.empty ? "empty" : "drawn");
      } catch (error) {
        if (seq !== drawSeq) return;
        note.textContent = `Drawing failed: ${error instanceof Error ? error.message : String(error)}`;
        section.setAttribute("data-state", "failed");
      }
    })();
  }

  /**
   * A 3D view's camera fitted to its scene area (CAS-770): `_fullLayout` size less
   * the margins; one relayout, `seam.figures.view` kept in step.
   */
  async function fitView(p: PlotlyStatic, gd: HTMLElement, fig: Figure): Promise<void> {
    type Size = { width?: number; height?: number; margin?: { l?: number; r?: number; t?: number; b?: number } };
    const full = (gd as unknown as { _fullLayout?: Size })._fullLayout;
    const m = full?.margin ?? {};
    const width = (full?.width ?? 0) - (m.l ?? 0) - (m.r ?? 0);
    const height = (full?.height ?? 0) - (m.t ?? 0) - (m.b ?? 0);
    const scene = (fig.layout.scene as Record<string, unknown> | undefined) ?? {};
    const cam = fitCamera((scene.camera as Parameters<typeof fitCamera>[0] | undefined) ?? null, width, height);
    await p.relayout(gd, { "scene.camera": cam });
    seam.figures.view = { data: fig.data, layout: { ...fig.layout, scene: { ...scene, camera: cam } } };
  }

  function baseNote(fig: Figure): string {
    return fig.empty ? "Nothing to draw" : fig.truncated ? "(cut)" : "";
  }

  /**
   * A 2D view's `plotly_relayout` (§16): autorange or the run's own ranges redraw
   * the run's items and send nothing; ranges equal to the last window are our own
   * echo (react, restyle) and send nothing; other ranges schedule a cas/plot. The
   * lines are re-clipped either way.
   */
  function relayouted(p: PlotlyStatic, gd: HTMLElement, seq: number, entry: Entry, event: unknown): void {
    if (seq !== drawSeq) return;
    const r = viewRanges(gd);
    if (r == null || viewFig == null) return;
    const keys = Object.keys((event as Record<string, unknown> | null) ?? {});
    if (keys.some((k) => k.endsWith("autorange")) || (runView != null && sameRanges(r, runView))) {
      resampler.cancel();
      lastWindow = runView;
      if (entry.graphics !== entry.run) {
        open(entry.line);
        return;
      }
      if (section.getAttribute("data-state") === "pending") {
        section.setAttribute("data-state", "drawn");
        note.textContent = baseNote(viewFig);
      }
    } else if (lastWindow == null || !sameRanges(r, lastWindow)) {
      lastWindow = r;
      const target: Target = { line: entry.line, ids: keptIds(entry.run), is3d: viewFig.is3d };
      resampler.schedule(target, { x: r.x, y: r.y });
    }
    void reclip(p, gd, seq);
  }

  /** The view's state after a re-sample (§16): `data-state`, `data-seq`, the note. */
  function showState(state: ResampleState, text: string, seq: number): void {
    if (current == null || viewFig == null) return;
    section.setAttribute("data-state", state);
    if (seq > 0) section.setAttribute("data-seq", String(seq));
    note.textContent = text !== "" ? text : baseNote(viewFig);
  }

  /**
   * An applied cas/plot answer: its graphics replace the entry's by id, then the
   * view is drawn again with `Plotly.react` at the user's current ranges, lines
   * clipped to them, and `seam.figures.view` refreshed.
   */
  async function applyAnswer(target: Target, result: PlotResult, _seq: number): Promise<void> {
    const entry = entries.find((e) => e.line === target.line);
    if (entry == null || current !== target.line || viewFig == null) return;
    const seq = drawSeq;
    const byId = new Map<number, Graphic>();
    for (const g of result.graphics) if (!("error" in g) && g.id != null) byId.set(g.id, g);
    entry.graphics = entry.graphics.map((g) => (g.id != null ? (byId.get(g.id) ?? g) : g));
    const p = await loadPlotly();
    if (seq !== drawSeq) return;
    const r = viewRanges(plot) ?? lastWindow;
    const fig = figure(entry.graphics, "view");
    if (r != null) {
      fig.layout = {
        ...fig.layout,
        xaxis: { ...(fig.layout.xaxis as Record<string, unknown>), range: [...r.x], autorange: false },
        yaxis: { ...(fig.layout.yaxis as Record<string, unknown>), range: [...r.y], autorange: false },
      };
      for (const t of fig.data) {
        const lines = (t.meta as { line?: number[] } | undefined)?.line;
        if (lines == null) continue;
        const c = clipLines(lines, r.x, r.y);
        t.x = c.x;
        t.y = c.y;
      }
      lastWindow = r;
    }
    viewFig = fig;
    await p.react(plot, fig.data, fig.layout, fig.config);
    if (seq !== drawSeq) return;
    const gd = plot as unknown as { data?: unknown; layout?: unknown };
    seam.figures.view = { data: gd.data ?? fig.data, layout: gd.layout ?? fig.layout };
  }

  /**
   * Re-clips the view's `line` traces (those with `meta.line`) to the window after
   * a zoom or pan (§14 `line`, §16), and refreshes `seam.figures.view`.
   */
  async function reclip(p: PlotlyStatic, gd: HTMLElement, seq: number): Promise<void> {
    if (seq !== drawSeq) return;
    const fig = viewFig;
    const r = viewRanges(gd);
    if (r == null || fig == null) return;
    const { x, y } = r;
    const traces: number[] = [];
    const xs: unknown[] = [];
    const ys: unknown[] = [];
    fig.data.forEach((t, k) => {
      const lines = (t.meta as { line?: number[] } | undefined)?.line;
      if (lines == null) return;
      const c = clipLines(lines, x, y);
      traces.push(k);
      xs.push(c.x);
      ys.push(c.y);
    });
    if (traces.length === 0) return;
    await p.restyle(gd, { x: xs, y: ys }, traces);
    if (seq !== drawSeq) return;
    const data = (gd as unknown as { data?: unknown }).data ?? fig.data;
    seam.figures.view = { data, layout: (gd as unknown as { layout?: unknown }).layout ?? fig.layout };
  }

  /** Draws one inline figure into `box`; the row's state follows. */
  async function drawInline(node: HTMLElement, box: HTMLElement, line: number, fig: Figure): Promise<void> {
    if (!node.isConnected) return;
    try {
      const p = await loadPlotly();
      if (!node.isConnected) return;
      const width = Math.max(box.clientWidth, 200);
      const height = fig.is3d ? INLINE_HEIGHT_3D : INLINE_HEIGHT_2D;
      const layout = { ...fig.layout, width, height };
      seam.figures[`inline:${line}`] = { data: fig.data, layout };
      if (!fig.is3d) {
        box.replaceChildren();
        await p.newPlot(box, fig.data, layout, fig.config);
        inlinePlots.push(box);
        box.dataset.width = String(width);
        resized.observe(box);
      } else {
        // The row's box takes the 3D height, so the PNG never spills over the next row.
        box.style.height = `${height}px`;
        // Off-screen at the inline size, taken as a PNG, purged (frees its WebGL context).
        const scratch = document.createElement("div");
        scratch.style.cssText = `position: fixed; left: -10000px; top: 0; width: ${width}px; height: ${height}px;`;
        document.body.append(scratch);
        let url: string;
        try {
          await p.newPlot(scratch, fig.data, layout, fig.config);
          url = await p.toImage(scratch, { format: "png", width, height });
        } finally {
          p.purge(scratch);
          scratch.remove();
        }
        const img = document.createElement("img");
        img.alt = `graph of line ${line}`;
        img.src = url;
        await img.decode();
        box.replaceChildren(img);
      }
      node.setAttribute("data-state", "drawn");
    } catch (error) {
      box.textContent = `Drawing failed: ${error instanceof Error ? error.message : String(error)}`;
      node.setAttribute("data-state", "failed");
    }
  }

  /** Reads the graph view's scene back (§18 scenario 14). */
  async function prove(): Promise<void> {
    seam.webgl = { renderer: null, colours: null };
    let gl: WebGLRenderingContext | WebGL2RenderingContext | null = null;
    for (const canvas of section.querySelectorAll("canvas")) {
      const context = canvas.getContext("webgl2") ?? canvas.getContext("webgl");
      if (context != null && !context.isContextLost()) {
        gl = context;
        break;
      }
    }
    if (gl == null) throw new Error("no live WebGL context on #graph canvas");
    const info = gl.getExtension("WEBGL_debug_renderer_info");
    seam.webgl.renderer = String(gl.getParameter(info != null ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
    const p = await loadPlotly();
    const url = await p.toImage(plot, { format: "png" });
    const img = new Image();
    img.src = url;
    await img.decode();
    const canvas = document.createElement("canvas");
    canvas.width = img.naturalWidth;
    canvas.height = img.naturalHeight;
    const context = canvas.getContext("2d");
    if (context == null) throw new Error("no 2D canvas context");
    context.drawImage(img, 0, 0);
    const pixels = context.getImageData(0, 0, canvas.width, canvas.height).data;
    const colours = new Set<number>();
    for (let k = 0; k < pixels.length; k += 4) colours.add((pixels[k] << 16) | (pixels[k + 1] << 8) | pixels[k + 2]);
    seam.webgl.colours = colours.size;
  }

  /** Exports the view as drawn (§17), at its on-screen size. */
  async function exportView(format: "svg" | "png"): Promise<void> {
    const line = current;
    if (line == null || viewFig == null) return;
    try {
      const p = await loadPlotly();
      const full = (plot as unknown as { _fullLayout?: { width?: number; height?: number } })._fullLayout;
      // Whole pixels: the view's height can be fractional (727.21875 on CI), a PNG's cannot.
      const px = (n: number | undefined): number | undefined => (n == null ? undefined : Math.round(n));
      const url = await p.toImage(plot, { format, width: px(full?.width), height: px(full?.height) });
      const saved = await deps.exportImage(url, format, line);
      section.setAttribute("data-export", `${saved ? format : "cancelled"} ${++exports}`);
    } catch (error) {
      note.textContent = `Export failed: ${error instanceof Error ? error.message : String(error)}`;
      section.setAttribute("data-export", `failed ${++exports}`);
    }
  }

  list.addEventListener("change", () => open(Number(list.value)));
  exportSvg.addEventListener("click", () => void exportView("svg"));
  exportPng.addEventListener("click", () => void exportView("png"));
  close.addEventListener("click", () => hide());

  return {
    show(answer) {
      for (const box of inlinePlots) {
        resized.unobserve(box);
        void loadPlotly().then((p) => p.purge(box));
      }
      inlinePlots = [];
      for (const key of Object.keys(seam.figures)) if (key.startsWith("inline:")) delete seam.figures[key];
      entries = answer.statements.flatMap((s) =>
        s.result?.graphics != null && s.result.graphics.length > 0
          ? [{ line: s.range.start.line + 1, input: s.result.input, graphics: s.result.graphics, run: s.result.graphics }]
          : [],
      );
      // Answers for the old version now drop; stale marks clear (§16 Runs).
      resampler.run(answer.version);
      fillList();
      if (!section.hidden) {
        const keep = entries.find((e) => e.line === current) ?? entries[0];
        open(keep?.line ?? null);
      }
    },
    inline(line, result) {
      const node = document.createElement("figure");
      node.className = "graphic";
      node.setAttribute("data-line", String(line));
      const box = document.createElement("div");
      box.className = "plot";
      node.append(box);
      const fig = figure(result.graphics ?? [], "inline");
      if (fig.truncated) {
        const caption = document.createElement("figcaption");
        caption.textContent = "(cut)";
        node.append(caption);
      }
      if (fig.empty) {
        // §14's fallback: the input as text.
        const input = document.createElement("code");
        input.className = "input";
        input.textContent = result.input;
        box.replaceWith(input);
        node.setAttribute("data-state", "empty");
      } else {
        box.textContent = "Drawing…";
        node.setAttribute("data-state", "pending");
        enqueue(() => drawInline(node, box, line, fig));
      }
      node.addEventListener("click", (event) => {
        // The row's own click would select the statement's range (§15).
        event.stopPropagation();
        open(line);
      });
      return node;
    },
    clear() {
      for (const box of inlinePlots) {
        resized.unobserve(box);
        void loadPlotly().then((p) => p.purge(box));
      }
      inlinePlots = [];
      seam.figures = {};
      entries = [];
      resampler.run(null);
      fillList();
      hide();
    },
    runPending(on) {
      resampler.pending(on);
    },
    plotting() {
      return resampler.out;
    },
    stop() {
      resampler.stop();
    },
  };
}
