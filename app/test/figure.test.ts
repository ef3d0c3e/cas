// figure.ts (CAS-DOC-62 §14, §18 layer 2): curve and surface traces, the picture
// rule, the window, skipped kinds and the empty picture. Plotly is never loaded.

import { describe, expect, it } from "vitest";
import { figure } from "../src/figure";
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

  it("skips unknown kinds and kinds not drawn yet", () => {
    const unknown = { kind: "hyperbola", foo: 1, style: STYLE, legend: null } as unknown as Item;
    const point: Item = { kind: "point", at: [1, 1], style: STYLE, legend: "A" };
    const curve: Item = { kind: "curve", runs: [[0, 0, 1, 1]], style: STYLE, legend: null };
    const fig = figure([graphic([unknown, point, curve])], "view");
    expect(fig.data).toHaveLength(1);
    expect(fig.data[0]!.type).toBe("scatter");
    expect(fig.empty).toBe(false);
  });

  it("flags an empty picture", () => {
    const unknown = { kind: "hyperbola", style: STYLE, legend: null } as unknown as Item;
    expect(figure([graphic([])], "inline").empty).toBe(true);
    expect(figure([graphic([unknown]), { id: 3, error: "gone" }], "inline").empty).toBe(true);
  });
});
