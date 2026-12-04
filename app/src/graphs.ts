// Graphics on the page (CAS-DOC-62 §13, §15, §18): the inline `figure.graphic`
// of each statement with graphics, the graph view `section#graph` (a third column
// of `#panes`) and the `window.casGraphs` test seam, set in every build. Plotly
// is imported on the first graphic, so a document without graphics never loads it.
// Inline 2D is a live static plot; inline 3D is drawn off-screen, taken as a PNG
// and purged, one at a time, so at most one transient WebGL context exists
// besides the graph view's.

import type { PlotlyStatic } from "plotly.js-gl3d-dist-min";
import { clipLines, type Figure, figure } from "./figure";
import type { Graphic, RunResult, ShownResult } from "./types";

const INLINE_HEIGHT = 220;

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
  graphics: Graphic[];
}

export interface Graphs {
  /** A new run answer (before the results pane shows it): resets the inline drawings, refreshes the view. */
  show(answer: RunResult): void;
  /** The inline `figure.graphic` for the statement at `line`; drawn once it is in the page. */
  inline(line: number, result: ShownResult): HTMLElement;
  /** After Reset: purges everything and closes the view. */
  clear(): void;
}

export function createGraphs(panes: HTMLElement): Graphs {
  const seam: CasGraphs = {
    figures: {},
    requests: [],
    csp: [],
    webgl: { renderer: null, colours: null },
    prove,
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
  header.append(list, note, close);
  const plot = document.createElement("div");
  plot.className = "plot";
  section.append(header, plot);
  panes.append(section);

  let entries: Entry[] = [];
  /** The view's line, or null when closed or showing nothing. */
  let current: number | null = null;
  /** Bumped by every view draw: a slower earlier draw does not mark a later one drawn. */
  let drawSeq = 0;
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

  function purgeView(): void {
    if (plotly == null) return;
    void plotly.then((p) => p.purge(plot)).catch(() => {});
  }

  function hide(): void {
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
    const fig = figure(entry.graphics, "view");
    note.textContent = fig.empty ? "Nothing to draw" : fig.truncated ? "(cut)" : "";
    section.setAttribute("data-state", "pending");
    void (async () => {
      try {
        const p = await loadPlotly();
        if (seq !== drawSeq) return;
        p.purge(plot);
        seam.figures.view = { data: fig.data, layout: fig.layout };
        const gd = await p.newPlot(plot, fig.data, fig.layout, fig.config);
        if (seq !== drawSeq) return;
        if (!fig.is3d) gd.on("plotly_relayout", () => void reclip(p, gd, seq, fig));
        section.setAttribute("data-state", fig.empty ? "empty" : "drawn");
      } catch (error) {
        if (seq !== drawSeq) return;
        note.textContent = `Drawing failed: ${error instanceof Error ? error.message : String(error)}`;
        section.setAttribute("data-state", "failed");
      }
    })();
  }

  /**
   * Re-clips the view's `line` traces (those with `meta.line`) to the window after
   * a zoom or pan (§14 `line`, §16), and refreshes `seam.figures.view`.
   */
  async function reclip(p: PlotlyStatic, gd: HTMLElement, seq: number, fig: Figure): Promise<void> {
    if (seq !== drawSeq) return;
    const full = (gd as unknown as { _fullLayout?: { xaxis?: { range?: number[] }; yaxis?: { range?: number[] } } })
      ._fullLayout;
    const xr = full?.xaxis?.range;
    const yr = full?.yaxis?.range;
    if (xr == null || yr == null) return;
    const x: [number, number] = [Number(xr[0]), Number(xr[1])];
    const y: [number, number] = [Number(yr[0]), Number(yr[1])];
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
      const layout = { ...fig.layout, width, height: INLINE_HEIGHT };
      seam.figures[`inline:${line}`] = { data: fig.data, layout };
      if (!fig.is3d) {
        box.replaceChildren();
        await p.newPlot(box, fig.data, layout, fig.config);
        inlinePlots.push(box);
        box.dataset.width = String(width);
        resized.observe(box);
      } else {
        // Off-screen at the inline size, taken as a PNG, purged (frees its WebGL context).
        const scratch = document.createElement("div");
        scratch.style.cssText = `position: fixed; left: -10000px; top: 0; width: ${width}px; height: ${INLINE_HEIGHT}px;`;
        document.body.append(scratch);
        let url: string;
        try {
          await p.newPlot(scratch, fig.data, layout, fig.config);
          url = await p.toImage(scratch, { format: "png", width, height: INLINE_HEIGHT });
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

  list.addEventListener("change", () => open(Number(list.value)));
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
          ? [{ line: s.range.start.line + 1, input: s.result.input, graphics: s.result.graphics }]
          : [],
      );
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
      fillList();
      hide();
    },
  };
}
