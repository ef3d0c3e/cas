// One statement's graphics as one Plotly figure (CAS-DOC-62 §14): pure, no
// Plotly import, so vitest covers it whole (§18). 2.8 T2 draws `curve` and
// `surface`; T3 the 2D marks (`point`, `segment`, `line`, `vector`, `polygon`,
// `text`) and the 2D axes; T4 the regions (`cells`, `arc`); T6 the 3D kinds
// (`curve3d`, `segment3d`, `vector3d`, a 2D `vector` in 3D), the surface palette,
// the scene axes and the camera from the view's quaternion. Every other kind,
// known or unknown, is skipped (CAS-DOC-63 §8). T13: a polygon beside a curve or
// line fills at 0.4 (an unset y / z range comes from the server's bulk rule).
// 2.9 T6: the 2D window grows to hold vectors and texts (`markWindow`); undecided
// cells beside a curve draw at 0.15, out of the legend; a legend name shows once.
// 2.9 T7: 2D titles stand off the tick labels; axis units set no ticks; a 2D axis
// colour paints the zero line; inline 3D has no margin, 4 ticks and a nearer
// camera; 3D traces hover as one line; the view's 3D scene has no Plotly hover label.
// 2.9 T13: the view's 3D camera backs off for a portrait scene (`fitCamera`, CAS-770).

import type {
  ArcItem,
  CellsItem,
  Curve3dItem,
  CurveItem,
  DrawnGraphic,
  Graphic,
  Item,
  Pair,
  PointItem,
  PolygonItem,
  Segment3dItem,
  SegmentItem,
  Style,
  SurfaceItem,
  TextItem,
  Triple,
  View,
} from "./types";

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

/** An escaped vector end's margin past the window, a share of the view's span. */
const VECTOR_MARGIN = 0.05;
/** One text line's room above or below its anchor, a share of span(y). */
const TEXT_HEIGHT = 0.1;
/** A text's room beside its anchor per character, a share of span(x), at most TEXT_WIDTH_MAX. */
const TEXT_CHAR = 0.015;
const TEXT_WIDTH_MAX = 0.5;

/**
 * The 2D window `x` by `y` grown (never shrunk) to hold every `vector`'s ends (an
 * escaped end gets VECTOR_MARGIN of the span past it) and every `text`'s anchor
 * plus its glyphs' room on its quadrant's side (above for 1/2, below for 3/4;
 * right for 1/4, left for 2/3). Margins use the view's span before growth; an
 * axis whose union is null stays null.
 */
export function markWindow(graphics: DrawnGraphic[], x: Pair | null, y: Pair | null): [Pair | null, Pair | null] {
  const gx: Pair | null = x == null ? null : [x[0], x[1]];
  const gy: Pair | null = y == null ? null : [y[0], y[1]];
  const sx = x == null ? 0 : x[1] - x[0];
  const sy = y == null ? 0 : y[1] - y[0];
  const reach = (r: Pair | null, lo: number, hi: number): void => {
    if (r == null) return;
    r[0] = Math.min(r[0], lo);
    r[1] = Math.max(r[1], hi);
  };
  const escape = (r: Pair | null, v: number, margin: number): void => {
    if (r == null) return;
    if (v < r[0]) r[0] = v - margin;
    if (v > r[1]) r[1] = v + margin;
  };
  for (const g of graphics) {
    for (const item of g.items) {
      if (item.kind === "vector") {
        for (const p of [item.from, item.to]) {
          escape(gx, p[0], VECTOR_MARGIN * sx);
          escape(gy, p[1], VECTOR_MARGIN * sy);
        }
      } else if (item.kind === "text") {
        const [ax, ay] = item.at;
        const q = item.style.quadrant;
        const h = TEXT_HEIGHT * sy;
        const w = Math.min(TEXT_WIDTH_MAX, TEXT_CHAR * item.text.length) * sx;
        if (q === 3 || q === 4) reach(gy, ay - h, ay);
        else reach(gy, ay, ay + h);
        if (q === 2 || q === 3) reach(gx, ax - w, ax);
        else reach(gx, ax, ax + w);
      }
    }
  }
  return [gx, gy];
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

const SYMBOL: Record<Style["point"], string | null> = {
  cross: "x",
  rhombus: "diamond",
  plus: "cross",
  square: "square",
  invisible: null,
  triangle: "triangle-up",
  star: "star",
  point: "circle",
};

/** giac's quadrants, counter-clockwise from the upper right (§14). */
const QUADRANT: Record<number, string> = { 1: "top right", 2: "top left", 3: "bottom left", 4: "bottom right" };

function textposition(style: Style): string {
  return QUADRANT[style.quadrant] ?? "top right";
}

/** "#rrggbb" at `opacity` as rgba(). */
function rgba(color: string, opacity: number): string {
  const n = Number.parseInt(color.slice(1, 7), 16);
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${opacity})`;
}

/**
 * The part of the infinite line through `from` and `to` inside the window `x` by
 * `y`, as `[x0, y0, x1, y1]`; null when it misses the window or `from` = `to`.
 */
export function clipLine(from: Pair, to: Pair, x: Pair, y: Pair): [number, number, number, number] | null {
  const dx = to[0] - from[0];
  const dy = to[1] - from[1];
  if (dx === 0 && dy === 0) return null;
  let lo = -Infinity;
  let hi = Infinity;
  // Liang-Barsky on an unbounded parameter: each axis bounds t from both sides.
  for (const [p, d, a, b] of [
    [from[0], dx, x[0], x[1]],
    [from[1], dy, y[0], y[1]],
  ] as const) {
    if (d === 0) {
      if (p < Math.min(a, b) || p > Math.max(a, b)) return null;
      continue;
    }
    const t0 = (a - p) / d;
    const t1 = (b - p) / d;
    lo = Math.max(lo, Math.min(t0, t1));
    hi = Math.min(hi, Math.max(t0, t1));
  }
  if (lo > hi) return null;
  return [from[0] + lo * dx, from[1] + lo * dy, from[0] + hi * dx, from[1] + hi * dy];
}

/**
 * `lines` (flat `x0, y0, x1, y1, …`, two points per line, a trace's `meta.line`)
 * clipped to the window, joined by nulls: a line trace's `x` and `y`.
 */
export function clipLines(lines: number[], x: Pair, y: Pair): { x: (number | null)[]; y: (number | null)[] } {
  const xs: (number | null)[] = [];
  const ys: (number | null)[] = [];
  for (let k = 0; k + 3 < lines.length; k += 4) {
    const c = clipLine([lines[k], lines[k + 1]], [lines[k + 2], lines[k + 3]], x, y);
    if (c == null) continue;
    if (xs.length > 0) {
      xs.push(null);
      ys.push(null);
    }
    xs.push(c[0], c[2]);
    ys.push(c[1], c[3]);
  }
  return { x: xs, y: ys };
}

/** x and y as a 2D scatter or, in 3D, a scatter3d at z = 0. */
function at(xs: (number | null)[], ys: (number | null)[], is3d: boolean): Trace {
  if (!is3d) return { type: "scatter", x: xs, y: ys };
  return { type: "scatter3d", x: xs, y: ys, z: xs.map((v) => (v == null ? null : 0)) };
}

/** A point: a marker (none when `invisible`), with its legend as a label when `shownames` (§14 Legends). */
function point(item: PointItem, is3d: boolean, shownames: boolean): Trace | null {
  const symbol = SYMBOL[item.style.point];
  const label = shownames && item.legend != null && !item.style.hidden ? item.legend : null;
  if (symbol == null && label == null) return null;
  const mode = symbol == null ? "text" : label == null ? "markers" : "markers+text";
  const t: Trace = { ...at([item.at[0]], [item.at[1]], is3d), mode, showlegend: false };
  if (symbol != null) {
    t.marker = { symbol, size: 3 + 3 * item.style.pointWidth, color: item.style.color };
  }
  if (label != null) {
    t.text = [label];
    t.textposition = textposition(item.style);
    t.textfont = { color: item.style.color };
  }
  return t;
}

function segment(item: SegmentItem, is3d: boolean): Trace {
  return {
    ...at([item.from[0], item.to[0]], [item.from[1], item.to[1]], is3d),
    mode: "lines",
    line: line(item.style),
    ...legend(item),
  };
}

/** A line clipped to the window; `meta.line` keeps `from` and `to` for re-clipping (graphs.ts). */
function infinite(item: SegmentItem, is3d: boolean, x: Pair | null, y: Pair | null): Trace {
  const lines = [item.from[0], item.from[1], item.to[0], item.to[1]];
  const clipped = x != null && y != null ? clipLines(lines, x, y) : { x: [item.from[0], item.to[0]], y: [item.from[1], item.to[1]] };
  return { ...at(clipped.x, clipped.y, is3d), mode: "lines", line: line(item.style), meta: { line: lines }, ...legend(item) };
}

/**
 * A polygon closed back to its first point; filled in 2D by the style, at 0.4 of
 * its opacity when `translucent` (its graphic also draws a curve or line: plotarea).
 */
function polygon(item: PolygonItem, is3d: boolean, translucent = false): Trace | null {
  const xs: number[] = [];
  const ys: number[] = [];
  for (let k = 0; k + 1 < item.points.length; k += 2) {
    xs.push(item.points[k]);
    ys.push(item.points[k + 1]);
  }
  if (xs.length === 0) return null;
  xs.push(xs[0]);
  ys.push(ys[0]);
  const t: Trace = { ...at(xs, ys, is3d), mode: "lines", line: line(item.style), ...legend(item) };
  if (!is3d && item.style.fill) {
    t.fill = "toself";
    t.fillcolor = rgba(item.style.color, (translucent ? 0.4 : 1) * item.style.opacity);
  }
  return t;
}

/**
 * Undecided cells beside a curve (plotimplicit, plotcontour) only mark where the
 * curve's sampling was unsure: the curve is the answer, so they stay faint and out
 * of the legend; lone cells (plotinequation) keep 0.4, they are part of the region.
 */
const UNDECIDED_BESIDE = 0.15;

/**
 * Cells: the decided rectangles one filled trace per colour (`colors[k]`, else the
 * style's, opaque, no outline), the undecided one trace in the style's colour at
 * 0.4 (beside a curve: UNDECIDED_BESIDE, out of the legend). Rectangles are closed
 * and null-separated; in 3D their outlines at z = 0.
 */
function cells(item: CellsItem, is3d: boolean, beside = false): Trace[] {
  const groups = new Map<string, number[]>();
  for (let k = 0; k + 3 < item.decided.length; k += 4) {
    const color = item.colors?.[k / 4] ?? item.style.color;
    const rects = groups.get(color) ?? [];
    rects.push(...item.decided.slice(k, k + 4));
    groups.set(color, rects);
  }
  const out: Trace[] = [];
  const draw = (rects: number[], color: string, opacity: number, quiet = false): void => {
    if (rects.length < 4) return;
    const xs: (number | null)[] = [];
    const ys: (number | null)[] = [];
    for (let k = 0; k + 3 < rects.length; k += 4) {
      const [x0, x1, y0, y1] = rects.slice(k, k + 4);
      if (xs.length > 0) {
        xs.push(null);
        ys.push(null);
      }
      xs.push(x0, x1, x1, x0, x0);
      ys.push(y0, y0, y1, y1, y0);
    }
    const t: Trace = { ...at(xs, ys, is3d), mode: "lines", connectgaps: false, ...legend(item) };
    if (quiet) t.showlegend = false;
    if (is3d) {
      t.line = { color, width: item.style.lineWidth };
      if (opacity < 1) t.opacity = opacity;
    } else {
      t.line = { color, width: 0 };
      t.fill = "toself";
      t.fillcolor = opacity < 1 ? rgba(color, opacity) : color;
    }
    out.push(t);
  };
  for (const [color, rects] of groups) draw(rects, color, 1);
  if (beside) draw(item.undecided, item.style.color, UNDECIDED_BESIDE, true);
  else draw(item.undecided, item.style.color, 0.4);
  return out;
}

/**
 * An arc: center + radius (cos t, sin t), t from `angles[0]` to `angles[1]`
 * counter-clockwise, at most 1° a step and at least 8 points. Filled, the sector
 * (center, arc, center) with the style's fill; in 3D its outline at z = 0.
 */
function arc(item: ArcItem, is3d: boolean): Trace {
  const [a0, a1] = item.angles;
  let span = a1 - a0;
  if (span < 0) span = (span % (2 * Math.PI)) + 2 * Math.PI;
  // 1e-9: a whole number of degrees must not gain a step from rounding.
  const steps = Math.max(7, Math.ceil((span * 180) / Math.PI - 1e-9));
  const xs: number[] = [];
  const ys: number[] = [];
  for (let s = 0; s <= steps; s++) {
    const t = a0 + (span * s) / steps;
    xs.push(item.center[0] + item.radius * Math.cos(t));
    ys.push(item.center[1] + item.radius * Math.sin(t));
  }
  if (item.style.fill) {
    xs.unshift(item.center[0]);
    ys.unshift(item.center[1]);
    xs.push(item.center[0]);
    ys.push(item.center[1]);
  }
  const t: Trace = { ...at(xs, ys, is3d), mode: "lines", line: line(item.style), ...legend(item) };
  if (!is3d && item.style.fill) {
    t.fill = "toself";
    t.fillcolor = rgba(item.style.color, item.style.opacity);
  }
  return t;
}

function text(item: TextItem, is3d: boolean): Trace {
  return {
    ...at([item.at[0]], [item.at[1]], is3d),
    mode: "text",
    text: [item.text],
    textposition: textposition(item.style),
    textfont: { color: item.style.color },
    ...legend(item),
  };
}

/** A vector as a layout annotation (2D only): an arrow from `from` to `to`. */
function arrow(item: SegmentItem): Trace {
  return {
    x: item.to[0],
    y: item.to[1],
    ax: item.from[0],
    ay: item.from[1],
    xref: "x",
    yref: "y",
    axref: "x",
    ayref: "y",
    showarrow: true,
    text: "",
    arrowhead: 2,
    arrowcolor: item.style.color,
    arrowwidth: item.style.lineWidth,
  };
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

/** A space curve's runs joined by a null triple (a gap, never a segment). */
function curve3d(item: Curve3dItem): Trace {
  const x: (number | null)[] = [];
  const y: (number | null)[] = [];
  const z: (number | null)[] = [];
  item.runs.forEach((run, r) => {
    if (r > 0) {
      x.push(null);
      y.push(null);
      z.push(null);
    }
    for (let k = 0; k + 2 < run.length; k += 3) {
      x.push(run[k]);
      y.push(run[k + 1]);
      z.push(run[k + 2]);
    }
  });
  return { type: "scatter3d", mode: "lines", x, y, z, connectgaps: false, line: line(item.style), ...legend(item) };
}

function segment3d(item: Segment3dItem): Trace {
  const { from, to } = item;
  return {
    type: "scatter3d",
    mode: "lines",
    x: [from[0], to[0]],
    y: [from[1], to[1]],
    z: [from[2], to[2]],
    line: line(item.style),
    ...legend(item),
  };
}

/** A 3D vector's head: its length as a fraction of the vector. */
const HEAD = 0.12;

/**
 * A 3D vector: its shaft (a segment3d) and a one-colour `cone` head with its tip
 * at `to`, `HEAD` of the vector long (absolute sizemode: the cone of the largest
 * vector, here the only one, is `sizeref` long). A null vector is its shaft only.
 */
function vector3d(item: Segment3dItem): Trace[] {
  const shaft = segment3d(item);
  const d = [item.to[0] - item.from[0], item.to[1] - item.from[1], item.to[2] - item.from[2]];
  const norm = Math.hypot(d[0], d[1], d[2]);
  if (!(norm > 0)) return [shaft];
  const color = item.style.color;
  const head: Trace = {
    type: "cone",
    x: [item.to[0]],
    y: [item.to[1]],
    z: [item.to[2]],
    u: [d[0] * HEAD],
    v: [d[1] * HEAD],
    w: [d[2] * HEAD],
    anchor: "tip",
    sizemode: "absolute",
    sizeref: norm * HEAD,
    colorscale: [
      [0, color],
      [1, color],
    ],
    showscale: false,
    hoverinfo: "skip",
    showlegend: false,
  };
  return [shaft, head];
}

/** A 2D point lifted to z = 0. */
function lift(p: Pair): Triple {
  return [p[0], p[1], 0];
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

/**
 * The item's trace (`cells`: its traces), or null for a kind not drawn yet or
 * unknown (skipped); a 2D `vector` is an annotation (see `figure`), in 3D a
 * vector3d at z = 0.
 */
function trace(
  item: Item,
  is3d: boolean,
  shownames: boolean,
  x: Pair | null,
  y: Pair | null,
  translucent = false,
  beside = false,
): Trace | Trace[] | null {
  switch (item.kind) {
    case "curve":
      return curve(item, is3d);
    case "surface":
      return surface(item);
    case "curve3d":
      return curve3d(item);
    case "segment3d":
      return segment3d(item);
    case "vector3d":
      return vector3d(item);
    case "vector":
      return is3d ? vector3d({ ...item, kind: "vector3d", from: lift(item.from), to: lift(item.to) }) : null;
    case "point":
      return point(item, is3d, shownames);
    case "segment":
      return segment(item, is3d);
    case "line":
      return infinite(item, is3d, x, y);
    case "polygon":
      return polygon(item, is3d, translucent);
    case "text":
      return text(item, is3d);
    case "cells":
      return cells(item, is3d, beside);
    case "arc":
      return arc(item, is3d);
    default:
      return null;
  }
}

const MERGED = new Set(["curve", "point", "segment", "line", "polygon", "text", "arc", "curve3d", "segment3d"]);

/** The merge key of an item (§14: same kind, same style, null legend), or null when it never merges. */
function mergeKey(item: Item): string | null {
  return item.legend == null && MERGED.has(item.kind) ? `${item.kind} ${JSON.stringify(item.style)}` : null;
}

/** Appends `t`'s points to `into` after a null separator (a gap); texts and `meta.line` follow. */
function merge(into: Trace, t: Trace): void {
  for (const key of ["x", "y", "z"]) {
    const a = into[key] as unknown[] | undefined;
    const b = t[key] as unknown[] | undefined;
    if (a != null && b != null) a.push(null, ...b);
  }
  const ta = into.text as string[] | undefined;
  const tb = t.text as string[] | undefined;
  if (ta != null && tb != null) ta.push("", ...tb);
  const ma = (into.meta as { line?: number[] } | undefined)?.line;
  const mb = (t.meta as { line?: number[] } | undefined)?.line;
  if (ma != null && mb != null) ma.push(...mb);
  if (into.mode === "lines") into.connectgaps = false;
}

/** The first graphic's non-null `f(view)` (§14 Window: each other view setting). */
function firstOf<T>(graphics: DrawnGraphic[], f: (v: View) => T | null): T | null {
  for (const g of graphics) {
    const v = f(g.view);
    if (v != null) return v;
  }
  return null;
}

/** One 2D axis (`i` 0 for x, 1 for y) from the view (§14 Axes from the view (2D)). */
function axis2d(i: 0 | 1, r: Pair | null, shown: DrawnGraphic[], axes: boolean): Trace {
  const out: Trace = { ...range(r) };
  if (!axes) return { ...out, visible: false };
  out.visible = true;
  const mode = firstOf(shown, (v) => v.axesMode);
  if (mode === 2) {
    // bar_plot: the y axis only, with ticks.
    Object.assign(
      out,
      i === 0
        ? { showline: false, ticks: "", showticklabels: false, zeroline: false, showgrid: false }
        : { showline: true, ticks: "outside", zeroline: false, showgrid: true },
    );
  } else if (mode === 3 || mode === 4) {
    // histogram (3) and horizontal boxwhisker (4): a frame, no zero lines.
    Object.assign(out, { showline: true, mirror: true, ticks: "outside", zeroline: false, showgrid: true });
    if (mode === 4 && i === 1) Object.assign(out, { ticks: "", showticklabels: false });
  } else {
    Object.assign(out, { zeroline: true, showgrid: true });
    // The other axis's colour paints this axis's zero line (yaxis's zero line is the x axis at y = 0).
    const other = firstOf(shown, (v) => v.axisColor[1 - i]);
    if (other != null) out.zerolinecolor = other;
  }
  return decorate(out, i, shown, true);
}

/**
 * An axis's ticks, title and colour from the view (`i` 0 x, 1 y, 2 z), as in 2D (§14).
 * Ticks come from xtick/ytick/ztick only: giac's gl_x_axis_unit is the axis's unit
 * text, not a tick spacing. 2D (`flat`): a named axis stands its title off the tick
 * labels; a colour sets `linecolor` only where `showline` is on (Plotly turns the
 * line on when `linecolor` is given).
 */
function decorate(out: Trace, i: 0 | 1 | 2, shown: DrawnGraphic[], flat: boolean): Trace {
  const tick = i === 2 ? firstOf(shown, (v) => v.ztick) : firstOf(shown, (v) => (i === 0 ? v.xtick : v.ytick));
  if (tick != null) Object.assign(out, { tick0: 0, dtick: tick });
  const name =
    i === 2
      ? firstOf(shown, (v) => v.zAxisName)
      : (firstOf(shown, (v) => v.axisName[i]) ?? firstOf(shown, (v) => v.labels?.[i] ?? null));
  const color = i === 2 ? firstOf(shown, (v) => v.zAxisColor) : firstOf(shown, (v) => v.axisColor[i]);
  if (color != null) {
    Object.assign(out, { tickcolor: color, tickfont: { color } });
    if (!flat || out.showline === true) out.linecolor = color;
  }
  if (name != null) {
    const title: Trace = flat ? { text: name, standoff: 8 } : { text: name };
    if (color != null) title.font = { color };
    out.title = title;
    if (flat) out.automargin = true;
  }
  return out;
}

/** One scene axis (§14 Axes and camera from the view (3D)); `axesMode` does not apply in 3D. */
function axis3d(i: 0 | 1 | 2, r: Pair | null, shown: DrawnGraphic[], axes: boolean): Trace {
  const out: Trace = { ...range(r) };
  if (!axes) return { ...out, visible: false };
  return decorate({ ...out, visible: true }, i, shown, false);
}

type Vec = { x: number; y: number; z: number };

/**
 * The scene camera for giac's quaternion `[x, y, z, w]` (normalised): eye
 * R^-1·(0, 0, 2), up R^-1·(0, 1, 0), centre 0; the identity looks down z with y
 * up. Null for a null or zero quaternion (Plotly's default camera).
 */
export function camera(q: [number, number, number, number] | null): { eye: Vec; up: Vec; center: Vec } | null {
  if (q == null) return null;
  const n = Math.hypot(q[0], q[1], q[2], q[3]);
  if (!(n > 0)) return null;
  // R^-1 is the rotation by the conjugate (-x, -y, -z, w): v + w t + q × t, t = 2 q × v.
  const [qx, qy, qz, w] = [-q[0] / n, -q[1] / n, -q[2] / n, q[3] / n];
  const rotate = (vx: number, vy: number, vz: number): Vec => {
    const tx = 2 * (qy * vz - qz * vy);
    const ty = 2 * (qz * vx - qx * vz);
    const tz = 2 * (qx * vy - qy * vx);
    return {
      x: vx + w * tx + (qy * tz - qz * ty),
      y: vy + w * ty + (qz * tx - qx * tz),
      z: vz + w * tz + (qx * ty - qy * tx),
    };
  };
  return { eye: rotate(0, 0, 2), up: rotate(0, 1, 0), center: { x: 0, y: 0, z: 0 } };
}

/**
 * The view's camera fitted to its scene area (CAS-770): Plotly's gl3d fov is
 * vertical, so a scene narrower than tall cuts the sides. The eye (`cam`'s, or
 * Plotly's default (1.25, 1.25, 1.25) for null) moves out by
 * s = max(1, 1.1·height/width); up, centre and direction stay. s = 1 for a size <= 0.
 */
export function fitCamera(
  cam: { eye: Vec; up: Vec; center: Vec } | null,
  width: number,
  height: number,
): { eye: Vec; up: Vec; center: Vec } {
  const base = cam ?? { eye: { x: 1.25, y: 1.25, z: 1.25 }, up: { x: 0, y: 0, z: 1 }, center: { x: 0, y: 0, z: 0 } };
  const s = width > 0 && height > 0 ? Math.max(1, (1.1 * height) / width) : 1;
  return {
    eye: { x: base.eye.x * s, y: base.eye.y * s, z: base.eye.z * s },
    up: { ...base.up },
    center: { ...base.center },
  };
}

/** Plotly's default colour cycle: a dark surface takes PALETTE[k % 10] (§14). */
const PALETTE = [
  "#1f77b4",
  "#ff7f0e",
  "#2ca02c",
  "#d62728",
  "#9467bd",
  "#8c564b",
  "#e377c2",
  "#7f7f7f",
  "#bcbd22",
  "#17becf",
];

/** The relative luminance of "#rrggbb" (sRGB, WCAG). */
function luminance(color: string): number {
  const n = Number.parseInt(color.slice(1, 7), 16);
  const linear = (c: number): number => {
    const s = c / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * linear((n >> 16) & 255) + 0.7152 * linear((n >> 8) & 255) + 0.0722 * linear(n & 255);
}

/**
 * The `k`-th surface of the figure with its colour: giac's dark defaults (56, 57,
 * 58: luminance < 0.05) take PALETTE[k % n], so each surface of a list differs and
 * a filled one shows its shading; any other colour is kept.
 */
function paletted(item: SurfaceItem, k: number): SurfaceItem {
  if (!(luminance(item.style.color) < 0.05)) return item;
  return { ...item, style: { ...item.style, color: PALETTE[k % PALETTE.length]! } };
}

function range(r: Pair | null): Trace {
  return r == null ? { autorange: true } : { range: [r[0], r[1]], autorange: false };
}

/** The 3D hover label: the point on one line, no trace box. */
const HOVER3D = "(%{x:.4g}, %{y:.4g}, %{z:.4g})<extra></extra>";

/** `graphics` as one figure for `mode` (§14, §15). */
export function figure(graphics: Graphic[], mode: Mode): Figure {
  const shown = drawn(graphics);
  const is3d = is3dPicture(shown);
  const ux = union(shown.map((g) => g.view.x));
  const uy = union(shown.map((g) => g.view.y));
  // 2D: grown to hold the vectors and texts (both the axes and `infinite` lines use it).
  const [x, y] = is3d ? [ux, uy] : markWindow(shown, ux, uy);
  const z = union(shown.map((g) => g.view.z));
  const data: Trace[] = [];
  const annotations: Trace[] = [];
  let surfaces = 0;
  for (const g of shown) {
    // Merging stays inside one graphic: a list of plots keeps one trace each.
    let lastKey: string | null = null;
    // plotarea: a filled polygon beside a curve or line fills translucent.
    const translucent = !is3d && g.items.some((item) => item.kind === "curve" || item.kind === "line");
    // plotimplicit, plotcontour: undecided cells beside a curve draw faint (UNDECIDED_BESIDE).
    const beside = g.items.some((item) => item.kind === "curve");
    for (const raw of g.items) {
      if (raw.kind === "vector" && !is3d) {
        // 2D: an annotation arrow (both modes); in 3D a vector3d (`trace`).
        annotations.push(arrow(raw));
        lastKey = null;
        continue;
      }
      const item = raw.kind === "surface" ? paletted(raw, surfaces++) : raw;
      const t = trace(item, is3d, g.view.shownames, x, y, translucent, beside);
      if (t == null || Array.isArray(t)) {
        // cells (one trace per colour) and vector3d (shaft and head): never merged.
        if (t != null) data.push(...t);
        lastKey = null;
        continue;
      }
      const key = mergeKey(item);
      if (key != null && key === lastKey) merge(data[data.length - 1], t);
      else data.push(t);
      lastKey = key;
    }
  }
  // Legend once: traces sharing a shown name form one legend group; only the first keeps its entry.
  const names = new Map<string, number>();
  for (const t of data) if (t.showlegend === true && typeof t.name === "string") names.set(t.name, (names.get(t.name) ?? 0) + 1);
  const listed = new Set<string>();
  for (const t of data) {
    if (t.showlegend !== true || typeof t.name !== "string" || (names.get(t.name) ?? 0) < 2) continue;
    t.legendgroup = t.name;
    if (listed.has(t.name)) t.showlegend = false;
    else listed.add(t.name);
  }
  const axes = shown[0]?.view.axes ?? true;
  const ortho = shown[0]?.view.ortho ?? false;
  const title = first(shown, "title");
  const inline = mode === "inline";

  const margin = is3d
    ? inline
      ? { l: 0, r: 0, t: title == null ? 0 : 28, b: 0 }
      : { l: 24, r: 24, t: title == null ? 32 : 48, b: 24 }
    : inline
      ? { l: 32, r: 8, t: title == null ? 8 : 28, b: 24 }
      : { l: 48, r: 16, t: title == null ? 16 : 40, b: 40 };
  const layout: Record<string, unknown> = { showlegend: data.some((t) => t.showlegend === true), margin };
  if (title != null) layout.title = { text: title };
  if (is3d) {
    // A single-line hover label on every hoverable 3D trace (view and inline).
    for (const t of data) {
      if ((t.type === "mesh3d" || t.type === "scatter3d") && t.hoverinfo !== "skip") t.hovertemplate = HOVER3D;
    }
    const scene: Record<string, unknown> = {
      xaxis: axis3d(0, x, shown, axes),
      yaxis: axis3d(1, y, shown, axes),
      zaxis: axis3d(2, z, shown, axes),
      aspectmode: ortho ? "data" : "cube",
    };
    const cam = camera(firstOf(shown, (v) => v.quaternion));
    if (inline) {
      // The small inline picture: fewer, smaller ticks and the camera 0.8 nearer (Plotly's default eye is 1.25 each).
      for (const key of ["xaxis", "yaxis", "zaxis"]) {
        const a = scene[key] as Trace;
        if (a.visible !== true) continue;
        if (a.dtick == null) a.nticks = 4;
        a.tickfont = { ...((a.tickfont as Trace | undefined) ?? {}), size: 11 };
      }
      if (cam == null) scene.camera = { eye: { x: 1, y: 1, z: 1 } };
      else scene.camera = { ...cam, eye: { x: cam.eye.x * 0.8, y: cam.eye.y * 0.8, z: cam.eye.z * 0.8 } };
    } else {
      if (cam != null) scene.camera = cam;
      // Plotly's own 3D label is cut at the scene's edge; the view shows the hovered point in #graph-hover.
      scene.hovermode = false;
    }
    layout.scene = scene;
  } else {
    layout.xaxis = axis2d(0, x, shown, axes);
    layout.yaxis = { ...axis2d(1, y, shown, axes), ...(ortho ? { scaleanchor: "x", scaleratio: 1 } : {}) };
    if (annotations.length > 0) layout.annotations = annotations;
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
    empty: data.length === 0 && annotations.length === 0,
    truncated: shown.some((g) => g.truncated),
  };
}
