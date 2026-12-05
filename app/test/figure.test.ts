// figure.ts (CAS-DOC-62 §14, §18 layer 2): curve and surface traces, the 2D marks
// (point, segment, line, vector, polygon, text), the regions (cells, arc), style
// fields, merging, the 2D
// axes from the view, line clipping, the picture rule, the window, skipped kinds
// and the empty picture; the 3D kinds (curve3d, segment3d, vector3d, a 2D vector
// in 3D), surface holes and palette, the scene axes and the camera; T13 the
// plotarea fill; 2.9 T6 marks inside the window, faint
// undecided cells beside a curve, legend once; 2.9 T7 axis titles, units and
// colours, inline 3D, 3D hover (the view's scene hovermode off). Plotly is never loaded.

import { describe, expect, it } from "vitest";
import { camera, clipLine, figure, fitCamera, markWindow } from "../src/figure";
import type { DrawnGraphic, Item, Style, View } from "../src/types";

const STYLE: Style = {
  color: "#ff0000",
  lineWidth: 2,
  line: "dash",
  cap: null,
  point: "point",
  pointWidth: 1,
  fill: false,
  opacity: 1,
  quadrant: 1,
  hidden: false,
};

function view(fields: Partial<View> = {}): View {
  return {
    x: [-2, 2],
    y: [-1, 4],
    axes: true,
    ortho: false,
    title: null,
    labels: null,
    xtick: null,
    ytick: null,
    shownames: false,
    axisUnit: [null, null],
    axisColor: [null, null],
    axisName: [null, null],
    z: null,
    ztick: null,
    zAxisUnit: null,
    zAxisColor: null,
    zAxisName: null,
    quaternion: null,
    texture: null,
    axesMode: null,
    ...fields,
  };
}

function graphic(items: Item[], fields: Partial<View> = {}): DrawnGraphic {
  return { id: 0, view: view(fields), items, truncated: false };
}

/** A `rows` by `cols` grid z = x + y, x = row, y = column, with `nulls` as `[row, col]` missing samples. */
function surface(rows: number, cols: number, fill: boolean, nulls: [number, number][], holes: number[]): Item {
  const points: (number | null)[] = [];
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      if (nulls.some(([a, b]) => a === r && b === c)) points.push(null, null, null);
      else points.push(r, c, r + c);
    }
  }
  return {
    kind: "surface",
    ranges: [0, rows - 1, 0, cols - 1],
    rows,
    cols,
    points,
    holes,
    style: { ...STYLE, fill },
    legend: null,
  };
}

/** The wire trace's segments as sorted "x,y-x,y" keys, between consecutive non-null points. */
function segments(trace: Record<string, unknown>): string[] {
  const x = trace.x as (number | null)[];
  const y = trace.y as (number | null)[];
  const out: string[] = [];
  for (let k = 0; k + 1 < x.length; k++) {
    if (x[k] == null || x[k + 1] == null) continue;
    const a = `${x[k]},${y[k]}`;
    const b = `${x[k + 1]},${y[k + 1]}`;
    out.push(a < b ? `${a}-${b}` : `${b}-${a}`);
  }
  return out;
}

describe("figure", () => {
  it("joins a curve's runs with a null gap and sets the 2D window", () => {
    const curve: Item = { kind: "curve", runs: [[-2, 4, -1, 1], [1, 1, 2, 4]], style: STYLE, legend: null };
    const fig = figure([graphic([curve])], "inline");
    expect(fig.is3d).toBe(false);
    expect(fig.empty).toBe(false);
    expect(fig.data).toHaveLength(1);
    const t = fig.data[0]!;
    expect(t.type).toBe("scatter");
    expect(t.mode).toBe("lines");
    expect(t.connectgaps).toBe(false);
    expect(t.x).toEqual([-2, -1, null, 1, 2]);
    expect(t.y).toEqual([4, 1, null, 1, 4]);
    expect(t.line).toEqual({ color: "#ff0000", width: 2, dash: "dash" });
    expect(fig.layout.xaxis).toMatchObject({ range: [-2, 2], autorange: false });
    expect(fig.layout.yaxis).toMatchObject({ range: [-1, 4], autorange: false });
    expect(fig.layout.scene).toBeUndefined();
    expect(fig.config.staticPlot).toBe(true);
  });

  it("takes the union of the graphics' windows", () => {
    const curve: Item = { kind: "curve", runs: [[0, 0, 1, 1]], style: STYLE, legend: null };
    const fig = figure([graphic([curve], { x: [-1, 1], y: [0, 1] }), graphic([curve], { x: [0, 3], y: [-2, 0.5] })], "view");
    expect(fig.layout.xaxis).toMatchObject({ range: [-1, 3] });
    expect(fig.layout.yaxis).toMatchObject({ range: [-2, 1] });
  });

  it("fills a surface with two triangles per drawn cell, leaving out null corners and holes", () => {
    // 3 by 3: cells (0,0) (0,1) (1,0) (1,1); (0,0) loses its corner, (1,1) is a hole.
    const fig = figure([graphic([surface(3, 3, true, [[0, 0]], [1, 1])], { z: [0, 4] })], "view");
    expect(fig.is3d).toBe(true);
    const t = fig.data[0]!;
    expect(t.type).toBe("mesh3d");
    expect(t.meta).toEqual({ rows: 3, cols: 3 });
    // Eight vertices, renumbered past the null: (0,1) is vertex 0.
    expect(t.x).toHaveLength(8);
    expect([(t.x as number[])[0], (t.y as number[])[0]]).toEqual([0, 1]);
    const i = t.i as number[];
    const j = t.j as number[];
    const k = t.k as number[];
    expect(i).toHaveLength(4);
    expect(j).toHaveLength(4);
    expect(k).toHaveLength(4);
    for (const v of [...i, ...j, ...k]) expect(v).toBeLessThan(8);
    // Every triangle lies in cell (0,1) or (1,0): no vertex (0,0) exists, none at (2,2).
    const xs = t.x as number[];
    const ys = t.y as number[];
    const corners = new Set([...i, ...j, ...k].map((v) => `${xs[v]},${ys[v]}`));
    expect(corners.has("2,2")).toBe(false);
    expect(t.flatshading).toBe(false);
    expect(fig.layout.scene).toMatchObject({ zaxis: { range: [0, 4] }, aspectmode: "cube" });
  });

  it("draws a wire mesh with each edge of each drawn cell once, broken by nulls", () => {
    // 3 by 3 with (0,0) missing: cells (0,1) (1,0) (1,1) drawn, 3 * 4 - 2 shared = 10 edges.
    const fig = figure([graphic([surface(3, 3, false, [[0, 0]], [])])], "view");
    const t = fig.data[0]!;
    expect(t.type).toBe("scatter3d");
    expect(t.mode).toBe("lines");
    expect(t.meta).toEqual({ rows: 3, cols: 3 });
    const all = segments(t);
    expect(all).toHaveLength(10);
    expect(new Set(all).size).toBe(10);
    expect((t.x as (number | null)[]).includes(null)).toBe(true);
    expect((t.z as (number | null)[]).every((z, n) => (z == null) === ((t.x as unknown[])[n] == null))).toBe(true);
  });

  it("is 3D when a graphic has view.z, and draws a 2D curve at z = 0", () => {
    const curve: Item = { kind: "curve", runs: [[0, 0, 1, 1], [2, 2, 3, 3]], style: STYLE, legend: null };
    const fig = figure([graphic([curve], { z: [-1, 1], ortho: true })], "view");
    expect(fig.is3d).toBe(true);
    const t = fig.data[0]!;
    expect(t.type).toBe("scatter3d");
    expect(t.z).toEqual([0, 0, null, 0, 0]);
    expect(fig.layout.scene).toMatchObject({ aspectmode: "data" });
    expect(fig.layout.xaxis).toBeUndefined();
  });

  it("skips unknown kinds", () => {
    const unknown = { kind: "hyperbola", foo: 1, style: STYLE, legend: null } as unknown as Item;
    const curve: Item = { kind: "curve", runs: [[0, 0, 1, 1]], style: STYLE, legend: null };
    const fig = figure([graphic([unknown, curve])], "view");
    expect(fig.data).toHaveLength(1);
    expect(fig.data[0]!.type).toBe("scatter");
    expect(fig.empty).toBe(false);
  });

  it("flags an empty picture", () => {
    const unknown = { kind: "hyperbola", style: STYLE, legend: null } as unknown as Item;
    expect(figure([graphic([])], "inline").empty).toBe(true);
    expect(figure([graphic([unknown]), { id: 3, error: "gone" }], "inline").empty).toBe(true);
  });

  it("draws a point as a marker, its legend a label only with shownames", () => {
    const style: Style = { ...STYLE, point: "rhombus", pointWidth: 2, quadrant: 3 };
    const p: Item = { kind: "point", at: [1, 2], style, legend: "A" };
    const plain = figure([graphic([p])], "view").data[0]!;
    expect(plain).toMatchObject({ type: "scatter", mode: "markers", x: [1], y: [2], showlegend: false });
    expect(plain.marker).toEqual({ symbol: "diamond", size: 9, color: "#ff0000" });
    expect(plain.text).toBeUndefined();
    const named = figure([graphic([p], { shownames: true })], "view");
    expect(named.data[0]).toMatchObject({ mode: "markers+text", text: ["A"], textposition: "bottom left" });
    expect(named.layout.showlegend).toBe(false);
    const hidden = figure([graphic([{ ...p, style: { ...style, hidden: true } }], { shownames: true })], "view");
    expect(hidden.data[0]).toMatchObject({ mode: "markers" });
    const invisible = figure([graphic([{ ...p, style: { ...style, point: "invisible" } }], { shownames: true })], "view");
    expect(invisible.data[0]).toMatchObject({ mode: "text", text: ["A"] });
    expect(invisible.data[0]!.marker).toBeUndefined();
  });

  it("maps every point symbol", () => {
    const symbols: [Style["point"], string][] = [
      ["cross", "x"],
      ["rhombus", "diamond"],
      ["plus", "cross"],
      ["square", "square"],
      ["triangle", "triangle-up"],
      ["star", "star"],
      ["point", "circle"],
    ];
    for (const [point, symbol] of symbols) {
      const p: Item = { kind: "point", at: [0, 0], style: { ...STYLE, point }, legend: null };
      expect((figure([graphic([p])], "view").data[0]!.marker as { symbol: string }).symbol).toBe(symbol);
    }
  });

  it("maps every dash style and the width", () => {
    const dashes: [Style["line"], string][] = [
      ["solid", "solid"],
      ["dash", "dash"],
      ["dot", "dot"],
      ["dashdot", "dashdot"],
      ["dashdotdot", "6px,3px,2px,3px,2px,3px"],
    ];
    for (const [line, dash] of dashes) {
      const s: Item = { kind: "segment", from: [0, 0], to: [1, 1], style: { ...STYLE, line, lineWidth: 4 }, legend: null };
      expect(figure([graphic([s])], "view").data[0]!.line).toEqual({ color: "#ff0000", width: 4, dash });
    }
  });

  it("draws a segment with its legend in the box, hidden when the style hides it", () => {
    const s: Item = { kind: "segment", from: [0, 1], to: [2, 3], style: STYLE, legend: "s" };
    const fig = figure([graphic([s])], "view");
    expect(fig.data[0]).toMatchObject({ type: "scatter", mode: "lines", x: [0, 2], y: [1, 3], name: "s", showlegend: true });
    expect(fig.layout.showlegend).toBe(true);
    const hidden = figure([graphic([{ ...s, style: { ...STYLE, hidden: true } }])], "view");
    expect(hidden.data[0]!.showlegend).toBe(false);
    expect(hidden.data[0]!.name).toBeUndefined();
    expect(hidden.layout.showlegend).toBe(false);
  });

  it("clips a line to the window and keeps its points in meta", () => {
    const l: Item = { kind: "line", from: [0, 0], to: [1, 1], style: STYLE, legend: null };
    const t = figure([graphic([l], { x: [-2, 2], y: [-1, 4] })], "inline").data[0]!;
    expect(t).toMatchObject({ type: "scatter", mode: "lines", x: [-1, 2], y: [-1, 2] });
    expect(t.meta).toEqual({ line: [0, 0, 1, 1] });
  });

  it("clipLine: diagonal, horizontal, vertical, a miss and a degenerate line", () => {
    expect(clipLine([0, 0], [1, 1], [-2, 2], [-1, 4])).toEqual([-1, -1, 2, 2]);
    expect(clipLine([5, 1], [6, 1], [-2, 2], [-1, 4])).toEqual([-2, 1, 2, 1]);
    expect(clipLine([1, -1], [1, 0], [-2, 2], [-1, 4])).toEqual([1, -1, 1, 4]);
    expect(clipLine([0, 9], [1, 9], [-2, 2], [-1, 4])).toBeNull();
    expect(clipLine([0, 10], [1, 11], [-2, 2], [-1, 4])).toBeNull();
    expect(clipLine([1, 1], [1, 1], [-2, 2], [-1, 4])).toBeNull();
    // Direction reversed: the same chord, from the far end.
    expect(clipLine([1, 1], [0, 0], [-2, 2], [-1, 4])).toEqual([2, 2, -1, -1]);
  });

  it("draws a vector as an annotation arrow, in both modes, and not as a trace", () => {
    const v: Item = { kind: "vector", from: [0, 0], to: [1, 2], style: { ...STYLE, lineWidth: 3 }, legend: null };
    for (const mode of ["inline", "view"] as const) {
      const fig = figure([graphic([v])], mode);
      expect(fig.data).toHaveLength(0);
      expect(fig.empty).toBe(false);
      expect(fig.layout.annotations).toEqual([
        {
          x: 1,
          y: 2,
          ax: 0,
          ay: 0,
          xref: "x",
          yref: "y",
          axref: "x",
          ayref: "y",
          showarrow: true,
          text: "",
          arrowhead: 2,
          arrowcolor: "#ff0000",
          arrowwidth: 3,
        },
      ]);
    }
  });

  it("closes a polygon and fills it at the style's opacity, the outline opaque", () => {
    const p: Item = { kind: "polygon", points: [0, 0, 1, 0, 0, 1], style: { ...STYLE, fill: true, opacity: 0.5 }, legend: null };
    const t = figure([graphic([p])], "view").data[0]!;
    expect(t).toMatchObject({ type: "scatter", mode: "lines", x: [0, 1, 0, 0], y: [0, 0, 1, 0], fill: "toself" });
    expect(t.fillcolor).toBe("rgba(255, 0, 0, 0.5)");
    expect((t.line as { color: string }).color).toBe("#ff0000");
    const open = figure([graphic([{ ...p, style: STYLE }])], "view").data[0]!;
    expect(open.fill).toBeUndefined();
  });

  it("outlines an unfilled polygon without a fill, filled at its opacity otherwise", () => {
    const pts = [0, 0, 2, 0, 2, 2, 0, 2];
    const filled = figure([graphic([{ kind: "polygon", points: pts, style: { ...STYLE, fill: true, opacity: 0.3 }, legend: null }])], "view");
    expect(filled.data[0]).toMatchObject({ fill: "toself", fillcolor: "rgba(255, 0, 0, 0.3)" });
    const outlined = figure([graphic([{ kind: "polygon", points: pts, style: STYLE, legend: null }])], "view");
    expect(outlined.data[0]!.fill).toBeUndefined();
    expect(outlined.data[0]!.fillcolor).toBeUndefined();
    expect(outlined.data[0]!.x).toEqual([0, 2, 2, 0, 0]);
  });

  it("fills a polygon beside a curve at 0.4 of its opacity (plotarea), a lone one at its opacity", () => {
    const p: Item = { kind: "polygon", points: [0, 0, 1, 0, 1, 1], style: { ...STYLE, fill: true, opacity: 1 }, legend: null };
    const c: Item = { kind: "curve", runs: [[0, 0, 1, 1]], style: { ...STYLE, color: "#0000ff" }, legend: null };
    const area = figure([graphic([p, p, c])], "view");
    expect(area.data).toHaveLength(2);
    expect(area.data[0]).toMatchObject({ fill: "toself", fillcolor: "rgba(255, 0, 0, 0.4)" });
    expect((area.data[0]!.line as { color: string }).color).toBe("#ff0000");
    const alone = figure([graphic([p])], "view");
    expect(alone.data[0]!.fillcolor).toBe("rgba(255, 0, 0, 1)");
  });

  describe("cells", () => {
    const cell = (fields: Partial<Extract<Item, { kind: "cells" }>>): Item => ({
      kind: "cells",
      decided: [],
      undecided: [],
      colors: null,
      style: STYLE,
      legend: null,
      ...fields,
    });

    it("fills the decided rectangles one trace per colour, opaque and unoutlined", () => {
      const item = cell({ decided: [0, 1, 0, 1, 1, 2, 0, 1, 2, 3, 0, 1], colors: ["#00ff00", "#0000ff", "#00ff00"] });
      const fig = figure([graphic([item])], "view");
      expect(fig.data).toHaveLength(2);
      const [green, blue] = fig.data;
      expect(green).toMatchObject({ type: "scatter", mode: "lines", fill: "toself", fillcolor: "#00ff00", line: { color: "#00ff00", width: 0 } });
      expect(green!.x).toEqual([0, 1, 1, 0, 0, null, 2, 3, 3, 2, 2]);
      expect(green!.y).toEqual([0, 0, 1, 1, 0, null, 0, 0, 1, 1, 0]);
      expect(blue).toMatchObject({ fillcolor: "#0000ff", x: [1, 2, 2, 1, 1], y: [0, 0, 1, 1, 0] });
    });

    it("draws the undecided rectangles in the style's colour at 0.4", () => {
      const fig = figure([graphic([cell({ decided: [0, 1, 0, 1], undecided: [1, 2, 0, 1, 2, 3, 0, 1] })])], "view");
      expect(fig.data).toHaveLength(2);
      expect(fig.data[0]).toMatchObject({ fillcolor: "#ff0000", x: [0, 1, 1, 0, 0] });
      expect(fig.data[1]).toMatchObject({ fill: "toself", fillcolor: "rgba(255, 0, 0, 0.4)", line: { width: 0 } });
      expect(fig.data[1]!.x).toEqual([1, 2, 2, 1, 1, null, 2, 3, 3, 2, 2]);
    });

    it("falls back to the style's colour without colors; empty lists draw nothing", () => {
      const fig = figure([graphic([cell({ decided: [0, 1, 0, 1, 1, 2, 0, 1] })])], "view");
      expect(fig.data).toHaveLength(1);
      expect(fig.data[0]!.fillcolor).toBe("#ff0000");
      const empty = figure([graphic([cell({})])], "view");
      expect(empty.data).toHaveLength(0);
      expect(empty.empty).toBe(true);
      expect(figure([graphic([cell({ undecided: [0, 1, 0, 1] })])], "view").data).toHaveLength(1);
    });

    it("never merges adjacent cells items", () => {
      const item = cell({ decided: [0, 1, 0, 1] });
      expect(figure([graphic([item, item])], "view").data).toHaveLength(2);
    });

    it("outlines the rectangles at z = 0 in 3D, no fill", () => {
      const item = cell({ decided: [0, 1, 0, 1], undecided: [1, 2, 0, 1] });
      const fig = figure([graphic([item], { z: [-1, 1] })], "view");
      expect(fig.is3d).toBe(true);
      expect(fig.data).toHaveLength(2);
      expect(fig.data[0]).toMatchObject({ type: "scatter3d", mode: "lines", z: [0, 0, 0, 0, 0], line: { color: "#ff0000", width: 2 } });
      expect(fig.data[0]!.fill).toBeUndefined();
      expect(fig.data[1]).toMatchObject({ type: "scatter3d", opacity: 0.4 });
    });
  });

  describe("arc", () => {
    const arcItem = (angles: [number, number], fill: boolean, opacity = 1): Item => ({
      kind: "arc",
      center: [1, 2],
      radius: 2,
      angles,
      style: { ...STYLE, fill, opacity },
      legend: null,
    });
    const close = (a: unknown, b: number): void => expect(a as number).toBeCloseTo(b, 9);

    it("draws an unfilled arc alone, one point per degree at most", () => {
      const t = figure([graphic([arcItem([0, Math.PI / 2], false)])], "view").data[0]!;
      expect(t).toMatchObject({ type: "scatter", mode: "lines" });
      expect(t.fill).toBeUndefined();
      const x = t.x as number[];
      const y = t.y as number[];
      expect(x).toHaveLength(91);
      close(x[0], 3);
      close(y[0], 2);
      close(x[90], 1);
      close(y[90], 4);
    });

    it("draws a filled arc as the sector through the center, at the style's opacity", () => {
      const t = figure([graphic([arcItem([0, Math.PI], true, 0.6)])], "view").data[0]!;
      expect(t).toMatchObject({ fill: "toself", fillcolor: "rgba(255, 0, 0, 0.6)", line: { color: "#ff0000" } });
      const x = t.x as number[];
      const y = t.y as number[];
      expect(x).toHaveLength(181 + 2);
      expect([x[0], y[0]]).toEqual([1, 2]);
      expect([x[x.length - 1], y[y.length - 1]]).toEqual([1, 2]);
      close(x[1], 3);
      close(x[181], -1);
    });

    it("keeps at least 8 points on a short arc", () => {
      const t = figure([graphic([arcItem([0, 0.01], false)])], "view").data[0]!;
      expect(t.x).toHaveLength(8);
    });

    it("wraps counter-clockwise when the end angle is below the start", () => {
      const t = figure([graphic([arcItem([(3 * Math.PI) / 2, 0], false)])], "view").data[0]!;
      const x = t.x as number[];
      const y = t.y as number[];
      expect(x).toHaveLength(91);
      close(x[0], 1);
      close(y[0], 0);
      // Through the fourth quadrant (x > center), not the long way round.
      expect(x[45]! > 1).toBe(true);
      close(x[90], 3);
      close(y[90], 2);
    });

    it("merges adjacent equal arcs with a null gap", () => {
      const a = arcItem([0, Math.PI / 2], true);
      const fig = figure([graphic([a, a])], "view");
      expect(fig.data).toHaveLength(1);
      expect(fig.data[0]!.x).toHaveLength(2 * 93 + 1);
    });

    it("draws the arc and its two radii at z = 0 in 3D, no fill", () => {
      const t = figure([graphic([arcItem([0, Math.PI / 2], true)], { z: [-1, 1] })], "view").data[0]!;
      expect(t.type).toBe("scatter3d");
      expect(t.fill).toBeUndefined();
      expect(t.x).toHaveLength(93);
      expect((t.z as number[]).every((v) => v === 0)).toBe(true);
      expect([(t.x as number[])[0], (t.x as number[])[92]]).toEqual([1, 1]);
    });
  });

  it("places text by quadrant, coloured by the style", () => {
    const positions = ["top right", "top left", "bottom left", "bottom right"];
    for (let q = 1; q <= 4; q++) {
      const t: Item = { kind: "text", at: [1, 1], text: `q${q}`, style: { ...STYLE, quadrant: q }, legend: null };
      expect(figure([graphic([t])], "view").data[0]).toMatchObject({
        type: "scatter",
        mode: "text",
        x: [1],
        y: [1],
        text: [`q${q}`],
        textposition: positions[q - 1],
        textfont: { color: "#ff0000" },
      });
    }
  });

  it("merges adjacent same-kind, same-style, null-legend items with null separators", () => {
    const a: Item = { kind: "segment", from: [0, 0], to: [1, 1], style: STYLE, legend: null };
    const b: Item = { kind: "segment", from: [2, 2], to: [3, 3], style: STYLE, legend: null };
    const fig = figure([graphic([a, b])], "view");
    expect(fig.data).toHaveLength(1);
    expect(fig.data[0]).toMatchObject({ x: [0, 1, null, 2, 3], y: [0, 1, null, 2, 3] });
    // A different style, a legend, or another kind between breaks the run.
    const c: Item = { ...b, style: { ...STYLE, color: "#00ff00" } };
    const d: Item = { ...b, legend: "d" };
    const e: Item = { kind: "point", at: [0, 0], style: STYLE, legend: null };
    expect(figure([graphic([a, c])], "view").data).toHaveLength(2);
    expect(figure([graphic([a, d])], "view").data).toHaveLength(2);
    expect(figure([graphic([a, e, b])], "view").data).toHaveLength(3);
    // Points and texts merge too, texts kept in order.
    const t1: Item = { kind: "text", at: [0, 0], text: "u", style: STYLE, legend: null };
    const t2: Item = { kind: "text", at: [1, 1], text: "v", style: STYLE, legend: null };
    expect(figure([graphic([t1, t2])], "view").data[0]).toMatchObject({ x: [0, null, 1], text: ["u", "", "v"] });
    // Lines keep every line's points for re-clipping.
    const l1: Item = { kind: "line", from: [0, 0], to: [1, 0], style: STYLE, legend: null };
    const l2: Item = { kind: "line", from: [0, 0], to: [0, 1], style: STYLE, legend: null };
    const lines = figure([graphic([l1, l2])], "view").data;
    expect(lines).toHaveLength(1);
    expect(lines[0]!.meta).toEqual({ line: [0, 0, 1, 0, 0, 0, 0, 1] });
    expect(lines[0]).toMatchObject({ x: [-2, 2, null, 0, 0], y: [0, 0, null, -1, 4] });
    // Two graphics never merge: a list of plots keeps one trace each.
    expect(figure([graphic([a]), graphic([b])], "view").data).toHaveLength(2);
  });

  it("draws 2D marks at z = 0 in 3D, a vector as a vector3d", () => {
    const items: Item[] = [
      { kind: "point", at: [1, 2], style: STYLE, legend: null },
      { kind: "segment", from: [0, 0], to: [1, 1], style: STYLE, legend: null },
      { kind: "line", from: [0, 0], to: [1, 1], style: STYLE, legend: null },
      { kind: "text", at: [1, 1], text: "t", style: STYLE, legend: null },
      { kind: "vector", from: [0, 0], to: [1, 1], style: STYLE, legend: null },
    ];
    const fig = figure([graphic(items, { z: [-1, 1] })], "view");
    // Four marks, then the vector's shaft and cone head.
    expect(fig.data).toHaveLength(6);
    for (const t of fig.data) {
      expect((t.z as (number | null)[]).every((z) => z === 0)).toBe(true);
    }
    for (const t of fig.data.slice(0, 5)) expect(t.type).toBe("scatter3d");
    expect(fig.data[0]).toMatchObject({ mode: "markers" });
    expect(fig.data[2]).toMatchObject({ x: [-1, 2], y: [-1, 2] });
    expect(fig.data[3]).toMatchObject({ mode: "text" });
    expect(fig.data[4]).toMatchObject({ mode: "lines", x: [0, 1], y: [0, 1], z: [0, 0] });
    expect(fig.data[5]).toMatchObject({ type: "cone", x: [1], y: [1], z: [0], anchor: "tip" });
    expect(fig.layout.annotations).toBeUndefined();
  });

  describe("3D kinds", () => {
    const close = (a: unknown, b: number): void => expect(a as number).toBeCloseTo(b, 9);

    it("leaves hole cells and null corners out, filled and wire", () => {
      // 3 by 4: six cells; (0,0) loses its corner (0,0), (1,2) is a hole: four drawn.
      const filled = figure([graphic([surface(3, 4, true, [[0, 0]], [1, 2])])], "view").data[0]!;
      expect(filled.i).toHaveLength(8);
      const xs = filled.x as number[];
      const ys = filled.y as number[];
      const tri = (filled.i as number[]).map((a, n) => [a, (filled.j as number[])[n]!, (filled.k as number[])[n]!]);
      // No triangle lies in the hole cell: none has a corner (2,3), the hole's far corner, with (1,2).
      for (const t of tri) {
        const at = t.map((v) => `${xs[v]},${ys[v]}`);
        expect(at.includes("1,2") && at.includes("2,3")).toBe(false);
      }
      const wire = figure([graphic([surface(3, 4, false, [[0, 0]], [1, 2])])], "view").data[0]!;
      const edges = segments(wire);
      // Four cells, 16 edges less 3 shared; the hole's own edges (1,3)-(2,3) and (2,2)-(2,3) are not drawn.
      expect(edges).toHaveLength(13);
      expect(new Set(edges).size).toBe(13);
      expect(edges).not.toContain("1,3-2,3");
      expect(edges).not.toContain("2,2-2,3");
      expect(edges.some((e) => e.startsWith("0,0") || e.includes("-0,0"))).toBe(false);
    });

    it("splits a curve3d's runs with null triples", () => {
      const c: Item = { kind: "curve3d", runs: [[0, 0, 0, 1, 1, 1], [2, 2, 2, 3, 3, 3], [4, 4, 4, 5, 5, 5]], style: STYLE, legend: null };
      const fig = figure([graphic([c], { z: [0, 5] })], "view");
      expect(fig.is3d).toBe(true);
      const t = fig.data[0]!;
      expect(t).toMatchObject({ type: "scatter3d", mode: "lines", connectgaps: false });
      expect(t.x).toEqual([0, 1, null, 2, 3, null, 4, 5]);
      expect(t.z).toEqual([0, 1, null, 2, 3, null, 4, 5]);
      expect((t.x as unknown[]).filter((v) => v == null)).toHaveLength(2);
      // Adjacent equal curve3d items merge.
      expect(figure([graphic([c, c])], "view").data).toHaveLength(1);
    });

    it("draws a segment3d as a two-point line", () => {
      const s: Item = { kind: "segment3d", from: [0, 1, 2], to: [3, 4, 5], style: STYLE, legend: null };
      const fig = figure([graphic([s, s])], "view");
      expect(fig.data).toHaveLength(1);
      expect(fig.data[0]).toMatchObject({ type: "scatter3d", mode: "lines", x: [0, 3, null, 0, 3], z: [2, 5, null, 2, 5] });
    });

    it("draws a vector3d as a shaft and a cone at `to`, never merged", () => {
      const v: Item = { kind: "vector3d", from: [1, 1, 1], to: [1, 1, 3], style: STYLE, legend: null };
      const fig = figure([graphic([v, v])], "view");
      expect(fig.data).toHaveLength(4);
      const [shaft, head] = fig.data;
      expect(shaft).toMatchObject({ type: "scatter3d", mode: "lines", x: [1, 1], y: [1, 1], z: [1, 3] });
      expect(head).toMatchObject({
        type: "cone",
        x: [1],
        y: [1],
        z: [3],
        anchor: "tip",
        sizemode: "absolute",
        showscale: false,
        colorscale: [
          [0, "#ff0000"],
          [1, "#ff0000"],
        ],
      });
      // Along the vector, 12% of it.
      close((head!.u as number[])[0], 0);
      close((head!.v as number[])[0], 0);
      close((head!.w as number[])[0], 0.24);
      close(head!.sizeref, 0.24);
    });

    it("gives dark surfaces Plotly's palette by ordinal and keeps other colours", () => {
      const dark = (color: string, fill: boolean): Item => {
        const s = surface(2, 2, fill, [], []);
        return { ...s, style: { ...s.style, color } } as Item;
      };
      // giac's 56 and 57 (#000000, #002400), then an explicit red, then 58 (#004800).
      const fig = figure(
        [graphic([dark("#000000", true)]), graphic([dark("#002400", false)]), graphic([dark("#ff0000", true)]), graphic([dark("#004800", true)])],
        "view",
      );
      expect(fig.data[0]!.color).toBe("#1f77b4");
      expect((fig.data[1]!.line as { color: string }).color).toBe("#ff7f0e");
      expect(fig.data[2]!.color).toBe("#ff0000");
      expect(fig.data[3]!.color).toBe("#d62728");
    });

    it("scene axes: ticks, units, names and colours, z included; axes false hides all three", () => {
      const s = surface(2, 2, true, [], []);
      const scene = (fields: Partial<View>) =>
        figure([graphic([s], fields)], "view").layout.scene as Record<string, Record<string, unknown>>;
      const on = scene({ xtick: 0.5, axisUnit: [3, 2], zAxisUnit: 4, axisName: ["u", null], labels: ["a", "b"], zAxisName: "h" });
      expect(on.xaxis).toMatchObject({ visible: true, tick0: 0, dtick: 0.5, title: { text: "u" } });
      expect(on.xaxis!.title).toEqual({ text: "u" });
      expect(on.xaxis!.automargin).toBeUndefined();
      expect(on.yaxis).toMatchObject({ title: { text: "b" } });
      expect(on.zaxis).toMatchObject({ title: { text: "h" } });
      // Units set no ticks (gl_x_axis_unit is the unit text).
      expect(on.yaxis!.dtick).toBeUndefined();
      expect(on.zaxis!.dtick).toBeUndefined();
      expect(scene({ ztick: 1, zAxisUnit: 4 }).zaxis!.dtick).toBe(1);
      const colours = scene({ axisColor: [null, "#00ff00"], zAxisColor: "#0000ff", zAxisName: "h" });
      expect(colours.yaxis).toMatchObject({ linecolor: "#00ff00", tickcolor: "#00ff00", tickfont: { color: "#00ff00" } });
      expect(colours.zaxis).toMatchObject({ linecolor: "#0000ff", title: { text: "h", font: { color: "#0000ff" } } });
      expect(colours.xaxis!.linecolor).toBeUndefined();
      // axesMode does not apply in 3D.
      expect(scene({ axesMode: 2 }).xaxis).toMatchObject({ visible: true });
      expect(scene({ axesMode: 2 }).xaxis!.showline).toBeUndefined();
      const off = scene({ axes: false, xtick: 1 });
      for (const a of [off.xaxis, off.yaxis, off.zaxis]) expect(a!.visible).toBe(false);
      expect(off.xaxis!.dtick).toBeUndefined();
    });

    it("sets the camera from the view's quaternion; none for a null quaternion", () => {
      const id = camera([0, 0, 0, 1])!;
      for (const [v, e] of [
        [id.eye, [0, 0, 2]],
        [id.up, [0, 1, 0]],
        [id.center, [0, 0, 0]],
      ] as const) {
        close(v.x, e[0]);
        close(v.y, e[1]);
        close(v.z, e[2]);
      }
      // 90° about x (unnormalised on purpose): R^-1 turns z to y and y to -z.
      const turn = camera([1, 0, 0, 1])!;
      close(turn.eye.x, 0);
      close(turn.eye.y, 2);
      close(turn.eye.z, 0);
      close(turn.up.x, 0);
      close(turn.up.y, 0);
      close(turn.up.z, -1);
      expect(camera(null)).toBeNull();
      expect(camera([0, 0, 0, 0])).toBeNull();
      const s = surface(2, 2, true, [], []);
      const scene = (q: View["quaternion"]) =>
        figure([graphic([s], { quaternion: q })], "view").layout.scene as Record<string, unknown>;
      expect(scene([0, 0, 0, 1]).camera).toMatchObject({ center: { x: 0, y: 0, z: 0 } });
      expect(scene(null).camera).toBeUndefined();
    });

    it("fits the view's camera to its scene: s = max(1, 1.1·h/w) on the eye (CAS-770)", () => {
      const cam = camera([1, 0, 0, 1])!;
      const scaled = (w: number, h: number) => fitCamera(cam, w, h).eye;
      // Square: s = 1.1; landscape 800x400: s = 1; portrait 400x800: s = 2.2.
      for (const [w, h, s] of [
        [500, 500, 1.1],
        [800, 400, 1],
        [400, 800, 2.2],
        [0, 800, 1],
      ] as const) {
        const eye = scaled(w, h);
        close(eye.x, cam.eye.x * s);
        close(eye.y, cam.eye.y * s);
        close(eye.z, cam.eye.z * s);
      }
      const fit = fitCamera(cam, 400, 800);
      expect(fit.up).toEqual(cam.up);
      expect(fit.center).toEqual(cam.center);
      // Direction kept: the eye is parallel to cam's.
      const n = Math.hypot(fit.eye.x, fit.eye.y, fit.eye.z) / Math.hypot(cam.eye.x, cam.eye.y, cam.eye.z);
      close(fit.eye.x, cam.eye.x * n);
      close(fit.eye.y, cam.eye.y * n);
      close(fit.eye.z, cam.eye.z * n);
      // Null: Plotly's default camera, scaled.
      const def = fitCamera(null, 400, 800);
      for (const v of [def.eye.x, def.eye.y, def.eye.z]) close(v, 1.25 * 2.2);
      expect(def.up).toEqual({ x: 0, y: 0, z: 1 });
      expect(def.center).toEqual({ x: 0, y: 0, z: 0 });
    });
  });

  describe("2D axes from the view", () => {
    const curve: Item = { kind: "curve", runs: [[0, 0, 1, 1]], style: STYLE, legend: null };
    const axes = (fields: Partial<View>) => {
      const fig = figure([graphic([curve], fields)], "view");
      return { x: fig.layout.xaxis as Record<string, unknown>, y: fig.layout.yaxis as Record<string, unknown>, fig };
    };

    it("axes 1: ticks, grid and zero lines; axes 0: hidden", () => {
      const on = axes({});
      expect(on.x).toMatchObject({ visible: true, zeroline: true, showgrid: true });
      expect(on.y).toMatchObject({ visible: true, zeroline: true, showgrid: true });
      const off = axes({ axes: false });
      expect(off.x.visible).toBe(false);
      expect(off.y.visible).toBe(false);
      expect(axes({ axesMode: 7 }).x).toMatchObject({ zeroline: true, showgrid: true });
    });

    it("axesMode 2: the y axis only", () => {
      const { x, y } = axes({ axesMode: 2 });
      expect(x).toMatchObject({ showline: false, ticks: "", showticklabels: false, zeroline: false });
      expect(y).toMatchObject({ showline: true, ticks: "outside", zeroline: false });
    });

    it("axesMode 3: a frame with ticks, no zero lines; 4 without the y ticks", () => {
      const three = axes({ axesMode: 3 });
      for (const a of [three.x, three.y]) expect(a).toMatchObject({ showline: true, mirror: true, ticks: "outside", zeroline: false });
      const four = axes({ axesMode: 4 });
      expect(four.x).toMatchObject({ showline: true, mirror: true, ticks: "outside", zeroline: false });
      expect(four.y).toMatchObject({ showline: true, mirror: true, ticks: "", showticklabels: false, zeroline: false });
    });

    it("ortho, ticks, units, names, labels, colours and title", () => {
      expect(axes({ ortho: true }).y).toMatchObject({ scaleanchor: "x", scaleratio: 1 });
      expect(axes({}).y.scaleanchor).toBeUndefined();
      const ticks = axes({ xtick: 0.5, ytick: 2 });
      expect(ticks.x).toMatchObject({ tick0: 0, dtick: 0.5 });
      expect(ticks.y).toMatchObject({ tick0: 0, dtick: 2 });
      expect(axes({}).x.dtick).toBeUndefined();
      const units = axes({ axisUnit: [3, null] });
      // A unit sets no dtick.
      expect(units.x.dtick).toBeUndefined();
      expect(units.x.tick0).toBeUndefined();
      expect(units.y.dtick).toBeUndefined();
      expect(axes({ xtick: 1, axisUnit: [3, null] }).x.dtick).toBe(1);
      const names = axes({ axisName: ["time", null], labels: ["a", "b"] });
      expect(names.x.title).toEqual({ text: "time", standoff: 8 });
      expect(names.y.title).toEqual({ text: "b", standoff: 8 });
      expect(names.x.automargin).toBe(true);
      expect(axes({}).x.title).toBeUndefined();
      expect(axes({}).x.automargin).toBeUndefined();
      const colours = axes({ axisColor: ["#00ff00", null], axisName: ["u", "v"] });
      expect(colours.x).toMatchObject({
        tickcolor: "#00ff00",
        tickfont: { color: "#00ff00" },
        title: { text: "u", standoff: 8, font: { color: "#00ff00" } },
      });
      expect(colours.x.linecolor).toBeUndefined();
      expect(colours.y.linecolor).toBeUndefined();
      expect(axes({ title: "T" }).fig.layout.title).toEqual({ text: "T" });
    });
  });

  // 2.9 T6 (CAS-756, CAS-757): marks inside the window, faint undecided cells beside a curve, legend once.
  describe("marks, faint cells, legend once", () => {
    const xr = (fig: ReturnType<typeof figure>): number[] => (fig.layout.xaxis as { range: number[] }).range;
    const yr = (fig: ReturnType<typeof figure>): number[] => (fig.layout.yaxis as { range: number[] }).range;
    const vec = (from: [number, number], to: [number, number]): Item => ({ kind: "vector", from, to, style: STYLE, legend: null });
    const txt = (at: [number, number], s: string, quadrant: number): Item => ({ kind: "text", at, text: s, style: { ...STYLE, quadrant }, legend: null });
    const curveItem = (legend: string | null = null): Item => ({ kind: "curve", runs: [[0, 0, 1, 1]], style: STYLE, legend });
    const undecidedCells = (legend: string | null = null): Item => ({
      kind: "cells",
      decided: [],
      undecided: [0, 1, 0, 1],
      colors: null,
      style: STYLE,
      legend,
    });

    it("grows x past a vector tip by 5% of the span", () => {
      const fig = figure([graphic([vec([0, 0], [3, 1])])], "view");
      expect(xr(fig)[0]).toBe(-2);
      expect(xr(fig)[1]).toBeCloseTo(3.2, 12);
      expect(yr(fig)).toEqual([-1, 4]);
    });

    it("grows y above a quadrant 1 text at the top by 0.1 of span(y)", () => {
      const fig = figure([graphic([txt([0, 4], "t", 1)])], "view");
      expect(yr(fig)[0]).toBe(-1);
      expect(yr(fig)[1]).toBeCloseTo(4.5, 12);
      expect(xr(fig)).toEqual([-2, 2]);
    });

    it("grows left and below for a quadrant 3 text at the lower left corner", () => {
      const fig = figure([graphic([txt([-2, -1], "abc", 3)])], "view");
      expect(xr(fig)[0]).toBeCloseTo(-2 - 0.045 * 4, 12);
      expect(xr(fig)[1]).toBe(2);
      expect(yr(fig)[0]).toBeCloseTo(-1.5, 12);
      expect(yr(fig)[1]).toBe(4);
    });

    it("never shrinks the window, and keeps a null axis null", () => {
      const fig = figure([graphic([vec([0, 0], [1, 1]), txt([0, 1], "t", 1)])], "view");
      expect(xr(fig)).toEqual([-2, 2]);
      expect(yr(fig)).toEqual([-1, 4]);
      const g = graphic([vec([0, 0], [5, 5])]);
      const [x, y] = markWindow([g], null, [0, 1]);
      expect(x).toBeNull();
      expect(y![0]).toBe(0);
      expect(y![1]).toBeCloseTo(5.05, 12);
    });

    it("draws undecided cells at 0.15 out of the legend beside a curve, at 0.4 alone", () => {
      const beside = figure([graphic([curveItem(), undecidedCells("c")])], "view");
      expect(beside.data[1]).toMatchObject({ fillcolor: "rgba(255, 0, 0, 0.15)", showlegend: false });
      const alone = figure([graphic([undecidedCells("c")])], "view");
      expect(alone.data[0]).toMatchObject({ fillcolor: "rgba(255, 0, 0, 0.4)", name: "c", showlegend: true });
      const in3d = figure([graphic([curveItem(), undecidedCells()], { z: [-1, 1] })], "view");
      expect(in3d.data[1]).toMatchObject({ type: "scatter3d", opacity: 0.15, showlegend: false });
    });

    it("names a contour-like curve and its cells once in the legend", () => {
      const fig = figure([graphic([curveItem("1/2"), curveItem("1/2"), undecidedCells("1/2")])], "view");
      const shown = fig.data.filter((t) => t.showlegend === true);
      expect(shown).toHaveLength(1);
      expect(shown[0]).toMatchObject({ name: "1/2", legendgroup: "1/2" });
      expect(fig.data[1]).toMatchObject({ name: "1/2", legendgroup: "1/2", showlegend: false });
      expect(fig.layout.showlegend).toBe(true);
    });
  });

  // 2.9 T7 (CAS-758, CAS-759): titles off the ticks, units set no ticks, zero-line colours, inline 3D, 3D hover.
  describe("axis titles and colours, inline 3D, 3D hover", () => {
    const curve: Item = { kind: "curve", runs: [[0, 0, 1, 1]], style: STYLE, legend: null };
    const axes = (fields: Partial<View>) => {
      const fig = figure([graphic([curve], fields)], "inline");
      return { x: fig.layout.xaxis as Record<string, unknown>, y: fig.layout.yaxis as Record<string, unknown> };
    };
    const s = surface(2, 2, true, [], []);
    const fig3d = (mode: "inline" | "view", fields: Partial<View> = {}, items: Item[] = [s]) => figure([graphic(items, fields)], mode);
    const scene = (f: ReturnType<typeof figure>) => f.layout.scene as Record<string, Record<string, unknown>>;

    it("a named 2D axis gets automargin and a title standing off the ticks", () => {
      const { x, y } = axes({ axisName: ["u", null], axisColor: [null, "#0000ff"], labels: ["a", "b"] });
      expect(x).toMatchObject({ automargin: true, title: { text: "u", standoff: 8 } });
      expect(y).toMatchObject({ automargin: true, title: { text: "b", standoff: 8, font: { color: "#0000ff" } } });
    });

    it("axis units set no tick0/dtick in 2D or 3D; ticks still do", () => {
      const units = axes({ axisUnit: [2, 5] });
      for (const a of [units.x, units.y]) {
        expect(a.dtick).toBeUndefined();
        expect(a.tick0).toBeUndefined();
      }
      const sc = scene(fig3d("view", { axisUnit: [2, 5], zAxisUnit: 3 }));
      for (const a of [sc.xaxis, sc.yaxis, sc.zaxis]) expect(a!.dtick).toBeUndefined();
      expect(axes({ ytick: 0.25 }).y).toMatchObject({ tick0: 0, dtick: 0.25 });
    });

    it("default mode: x colour on yaxis.zerolinecolor, y colour on xaxis.zerolinecolor, no border line", () => {
      const { x, y } = axes({ axisColor: ["#ff0000", "#00ff00"] });
      expect(y.zerolinecolor).toBe("#ff0000");
      expect(x.zerolinecolor).toBe("#00ff00");
      expect(x).toMatchObject({ tickcolor: "#ff0000", tickfont: { color: "#ff0000" } });
      expect(y).toMatchObject({ tickcolor: "#00ff00", tickfont: { color: "#00ff00" } });
      for (const a of [x, y]) {
        expect(a.linecolor).toBeUndefined();
        expect(a.showline).not.toBe(true);
      }
      expect(axes({}).y.zerolinecolor).toBeUndefined();
    });

    it("modes 2-4: linecolor only where showline is on", () => {
      const two = axes({ axesMode: 2, axisColor: ["#ff0000", "#00ff00"] });
      expect(two.x.linecolor).toBeUndefined();
      expect(two.x.showline).toBe(false);
      expect(two.y).toMatchObject({ showline: true, linecolor: "#00ff00" });
      const three = axes({ axesMode: 3, axisColor: ["#ff0000", null] });
      expect(three.x).toMatchObject({ showline: true, linecolor: "#ff0000" });
      expect(three.y.zerolinecolor).toBeUndefined();
    });

    it("3D scene axes keep linecolor", () => {
      const sc = scene(fig3d("view", { axisColor: ["#ff0000", null], zAxisColor: "#0000ff" }));
      expect(sc.xaxis!.linecolor).toBe("#ff0000");
      expect(sc.zaxis!.linecolor).toBe("#0000ff");
    });

    it("inline 3D: no margin, 4 ticks of size 11, camera 0.8 nearer", () => {
      const f = fig3d("inline", { zAxisColor: "#0000ff", ztick: 1 });
      expect(f.layout.margin).toEqual({ l: 0, r: 0, t: 0, b: 0 });
      const sc = scene(f);
      expect(sc.xaxis).toMatchObject({ nticks: 4, tickfont: { size: 11 } });
      expect(sc.yaxis).toMatchObject({ nticks: 4, tickfont: { size: 11 } });
      expect(sc.zaxis!.nticks).toBeUndefined();
      expect(sc.zaxis!.tickfont).toEqual({ color: "#0000ff", size: 11 });
      expect(sc.camera).toEqual({ eye: { x: 1, y: 1, z: 1 } });
      expect(sc.hovermode).toBeUndefined();
      const turned = scene(fig3d("inline", { quaternion: [0, 0, 0, 1] })).camera as unknown as { eye: { x: number; y: number; z: number } };
      expect(turned.eye.x).toBeCloseTo(0, 9);
      expect(turned.eye.y).toBeCloseTo(0, 9);
      expect(turned.eye.z).toBeCloseTo(1.6, 9);
      expect(camera([0, 0, 0, 1])!.eye.z).toBeCloseTo(2, 12);
      const hidden = scene(fig3d("inline", { axes: false }));
      expect(hidden.xaxis!.nticks).toBeUndefined();
      expect(hidden.xaxis!.tickfont).toBeUndefined();
      // View mode: default camera, its own margin.
      const view = fig3d("view");
      expect(scene(view).camera).toBeUndefined();
      // View mode: Plotly's 3D hover label is off (the view's own readout shows the point).
      expect(scene(view).hovermode).toBe(false);
      expect(scene(view).xaxis!.nticks).toBeUndefined();
      expect(view.layout.margin).toEqual({ l: 24, r: 24, t: 32, b: 24 });
      expect(fig3d("view", { title: "T" }).layout.margin).toEqual({ l: 24, r: 24, t: 48, b: 24 });
    });

    it("3D hover: one line on mesh3d and scatter3d, never on a skipped cone; 2D has none", () => {
      const H = "(%{x:.4g}, %{y:.4g}, %{z:.4g})<extra></extra>";
      const wire = surface(2, 2, false, [], []);
      const vec: Item = { kind: "vector3d", from: [0, 0, 0], to: [0, 0, 1], style: STYLE, legend: null };
      for (const mode of ["inline", "view"] as const) {
        const f = fig3d(mode, {}, [s, wire]);
        expect(f.data.map((t) => t.hovertemplate)).toEqual([H, H]);
      }
      const arrows = figure([graphic([vec])], "view");
      expect(arrows.data.map((t) => t.type)).toEqual(["scatter3d", "cone"]);
      for (const t of arrows.data) {
        if (t.type === "cone") expect(t.hovertemplate).toBeUndefined();
        else expect(t.hovertemplate).toBe(H);
      }
      expect(figure([graphic([curve])], "view").data[0]!.hovertemplate).toBeUndefined();
    });
  });
});
