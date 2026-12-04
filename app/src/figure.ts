// One statement's graphics as one Plotly figure (CAS-DOC-62 §14): pure, no
// Plotly import, so vitest covers it whole (§18). 2.8 T2 draws `curve` and
// `surface`; every other kind, known or unknown, is skipped (CAS-DOC-63 §8)
// until T3-T6 add it.

import type { CurveItem, DrawnGraphic, Graphic, Item, Pair, Style, SurfaceItem, View } from "./types";

export type Mode = "inline" | "view";
export type Trace = Record<string, unknown>;

export interface Figure {
  data: Trace[];
  layout: Record<string, unknown>;
  config: Record<string, unknown>;
  /** The picture is 3D (§14's picture kind). */
  is3d: boolean;
  /** No item was drawn: the row shows its input instead (§14). */
  empty: boolean;
  /** Some graphic was cut by the server's budget: the caption says "(cut)". */
  truncated: boolean;
}

const KINDS_3D = new Set(["surface", "curve3d", "segment3d", "vector3d"]);

const DASH: Record<Style["line"], string> = {
  solid: "solid",
  dash: "dash",
  dot: "dot",
  dashdot: "dashdot",
  dashdotdot: "6px,3px,2px,3px,2px,3px",
};

function drawn(graphics: Graphic[]): DrawnGraphic[] {
  return graphics.filter((g): g is DrawnGraphic => !("error" in g));
}

/** The picture is 3D when any graphic holds a 3D item or has a `view.z`. */
export function is3dPicture(graphics: DrawnGraphic[]): boolean {
  return graphics.some((g) => g.view.z != null || g.items.some((item) => KINDS_3D.has(item.kind)));
}

/** The union of the non-null ranges; null when none. */
function union(ranges: (Pair | null)[]): Pair | null {
  let out: Pair | null = null;
  for (const r of ranges) {
    if (r == null) continue;
    out = out == null ? [r[0], r[1]] : [Math.min(out[0], r[0]), Math.max(out[1], r[1])];
  }
  return out;
}

/** The first graphic's non-null value of `key`. */
function first<K extends keyof View>(graphics: DrawnGraphic[], key: K): View[K] | null {
  for (const g of graphics) if (g.view[key] != null) return g.view[key];
  return null;
}

/** `name` and `showlegend` from an item's legend (§14 Legends). */
function legend(item: Item): Trace {
  return item.legend != null && !item.style.hidden
    ? { name: item.legend, showlegend: true }
    : { showlegend: false };
}

function line(style: Style): Trace {
  return { color: style.color, width: style.lineWidth, dash: DASH[style.line] ?? "solid" };
}

/** A curve's runs joined by a null pair (a gap, never a segment); in 3D at z = 0. */
function curve(item: CurveItem, is3d: boolean): Trace {
  const x: (number | null)[] = [];
  const y: (number | null)[] = [];
  item.runs.forEach((run, r) => {
    if (r > 0) {
      x.push(null);
      y.push(null);
    }
    for (let k = 0; k + 1 < run.length; k += 2) {
      x.push(run[k]);
      y.push(run[k + 1]);
    }
  });
  const common = { mode: "lines", x, y, connectgaps: false, line: line(item.style), ...legend(item) };
  if (!is3d) return { type: "scatter", ...common };
  return { type: "scatter3d", ...common, z: x.map((v) => (v == null ? null : 0)) };
}

/**
 * A surface: vertices are the non-null samples, renumbered; cell (i, j) is drawn
 * when its four corners are non-null and it is not a hole. Filled, a mesh3d of
 * two triangles per drawn cell; else a scatter3d wire mesh with every edge of a
 * drawn cell once, row and column polylines broken by nulls.
 */
function surface(item: SurfaceItem): Trace {
  const { rows, cols, points } = item;
  const index = new Array<number>(rows * cols).fill(-1);
  const x: number[] = [];
  const y: number[] = [];
  const z: number[] = [];
  for (let n = 0; n < rows * cols; n++) {
    const [px, py, pz] = [points[3 * n], points[3 * n + 1], points[3 * n + 2]];
    if (px == null || py == null || pz == null) continue;
    index[n] = x.length;
    x.push(px);
    y.push(py);
    z.push(pz);
  }
  const holes = new Set<number>();
  for (let k = 0; k + 1 < item.holes.length; k += 2) holes.add(item.holes[k] * cols + item.holes[k + 1]);
  const at = (r: number, c: number): number => index[r * cols + c];
  const cell = (r: number, c: number): boolean =>
    r >= 0 &&
    c >= 0 &&
    r < rows - 1 &&
    c < cols - 1 &&
    !holes.has(r * cols + c) &&
    at(r, c) >= 0 &&
    at(r + 1, c) >= 0 &&
    at(r, c + 1) >= 0 &&
    at(r + 1, c + 1) >= 0;
  const meta = { rows, cols };

  if (item.style.fill) {
    const i: number[] = [];
    const j: number[] = [];
    const k: number[] = [];
    for (let r = 0; r < rows - 1; r++) {
      for (let c = 0; c < cols - 1; c++) {
        if (!cell(r, c)) continue;
        const [a, b, d, e] = [at(r, c), at(r + 1, c), at(r + 1, c + 1), at(r, c + 1)];
        i.push(a, a);
        j.push(b, d);
        k.push(d, e);
      }
    }
    return {
      type: "mesh3d",
      x,
      y,
      z,
      i,
      j,
      k,
      color: item.style.color,
      opacity: item.style.opacity,
      flatshading: false,
      meta,
      ...legend(item),
    };
  }

  const wx: (number | null)[] = [];
  const wy: (number | null)[] = [];
  const wz: (number | null)[] = [];
  // One polyline per maximal run of present edges along a row or a column.
  const polyline = (count: number, vertex: (s: number) => number, present: (s: number) => boolean): void => {
    let open = false;
    for (let s = 0; s + 1 < count; s++) {
      if (!present(s)) {
        open = false;
        continue;
      }
      if (!open) {
        if (wx.length > 0) {
          wx.push(null);
          wy.push(null);
          wz.push(null);
        }
        const v = vertex(s);
        wx.push(x[v]);
        wy.push(y[v]);
        wz.push(z[v]);
        open = true;
      }
      const v = vertex(s + 1);
      wx.push(x[v]);
      wy.push(y[v]);
      wz.push(z[v]);
    }
  };
  for (let r = 0; r < rows; r++) {
    polyline(cols, (c) => at(r, c), (c) => cell(r, c) || cell(r - 1, c));
  }
  for (let c = 0; c < cols; c++) {
    polyline(rows, (r) => at(r, c), (r) => cell(r, c) || cell(r, c - 1));
  }
  return {
    type: "scatter3d",
    mode: "lines",
    x: wx,
    y: wy,
    z: wz,
    connectgaps: false,
    line: { color: item.style.color, width: item.style.lineWidth },
    meta,
    ...legend(item),
  };
}

/** The item's trace, or null for a kind not drawn yet or unknown (skipped). */
function trace(item: Item, is3d: boolean): Trace | null {
  switch (item.kind) {
    case "curve":
      return curve(item, is3d);
    case "surface":
      return surface(item);
    default:
      return null;
  }
}

function range(r: Pair | null): Trace {
  return r == null ? { autorange: true } : { range: [r[0], r[1]], autorange: false };
}

/** `graphics` as one figure for `mode` (§14, §15). */
export function figure(graphics: Graphic[], mode: Mode): Figure {
  const shown = drawn(graphics);
  const is3d = is3dPicture(shown);
  const data: Trace[] = [];
  for (const g of shown) {
    for (const item of g.items) {
      const t = trace(item, is3d);
      if (t != null) data.push(t);
    }
  }
  const x = union(shown.map((g) => g.view.x));
  const y = union(shown.map((g) => g.view.y));
  const z = union(shown.map((g) => g.view.z));
  const axes = shown[0]?.view.axes ?? true;
  const ortho = shown[0]?.view.ortho ?? false;
  const title = first(shown, "title");
  const inline = mode === "inline";

  const layout: Record<string, unknown> = {
    showlegend: data.some((t) => t.showlegend === true),
    margin: inline ? { l: 32, r: 8, t: title == null ? 8 : 28, b: 24 } : { l: 48, r: 16, t: title == null ? 16 : 40, b: 40 },
  };
  if (title != null) layout.title = { text: title };
  if (is3d) {
    layout.scene = {
      xaxis: { ...range(x), visible: axes },
      yaxis: { ...range(y), visible: axes },
      zaxis: { ...range(z), visible: axes },
      aspectmode: ortho ? "data" : "cube",
    };
  } else {
    layout.xaxis = { ...range(x), visible: axes, zeroline: true };
    layout.yaxis = { ...range(y), visible: axes, zeroline: true, ...(ortho ? { scaleanchor: "x", scaleratio: 1 } : {}) };
  }
  if (!inline) layout.autosize = true;

  const config: Record<string, unknown> = inline
    ? { staticPlot: true, displayModeBar: false }
    : {
        scrollZoom: true,
        displaylogo: false,
        modeBarButtonsToRemove: ["toImage", "select2d", "lasso2d"],
        doubleClick: "reset",
        responsive: true,
      };

  return {
    data,
    layout,
    config,
    is3d,
    empty: data.length === 0,
    truncated: shown.some((g) => g.truncated),
  };
}
