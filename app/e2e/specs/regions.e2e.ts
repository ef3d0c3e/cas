// Scenario 16, `regions` (CAS-DOC-62 §14, §15, §18): the region and statistics
// gallery e2e/regions.cas, one statement per line, drawn inline. Asserts what was
// handed to Plotly through `window.casGraphs`: filled shapes and their fill
// opacity, cell traces by kind (decided opaque, undecided at 0.4, at 0.15 beside a
// curve and out of the legend), the contour named once, bar names under the top, pie sectors and
// labels, merged marks, and the axesMode mappings; then the graph view of the
// inequation. Expected values follow crates/cas-core plot/tests.rs (area_shape,
// inequation_shape, implicit_shape, contour_shape, density_shape, histogram_data,
// bar_plot_shape, pie_shape, box_whisker_shape, linear_regression_plot_shape),
// plot/series.rs (scatterplot) and the cas-giac rows.

import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { $, browser, expect } from "@wdio/globals";
import { openText, runAndWait, shoot } from "../helpers";

const here = path.dirname(fileURLToPath(import.meta.url));
const TEXT = readFileSync(path.resolve(here, "../regions.cas"), "utf8").replace(/\n$/, "");
const LINES = TEXT.split("\n").length;
/** Plotly's import and eleven inline plots, one at a time. */
const DRAW_WAIT = 120000;

type Trace = Record<string, unknown>;
type Figure = { data: Trace[]; layout: Record<string, unknown> };

/** `window.casGraphs.figures[key]` (a string script: e2e has no DOM lib). */
async function figure(key: string): Promise<Figure> {
  const f: unknown = await browser.execute(`return window.casGraphs.figures[${JSON.stringify(key)}] ?? null;`);
  if (f == null || !Array.isArray((f as Figure).data)) throw new Error(`casGraphs.figures["${key}"] is missing`);
  return f as Figure;
}

/** Each inline figure's `[line, state]`. */
async function states(): Promise<[string, string][]> {
  const got: unknown = await browser.execute(
    `return [...document.querySelectorAll("figure.graphic")].map((f) => [f.getAttribute("data-line"), f.getAttribute("data-state")]);`,
  );
  return got as [string, string][];
}

function axis(f: Figure, name: "xaxis" | "yaxis"): Record<string, unknown> {
  return f.layout[name] as Record<string, unknown>;
}

const OPAQUE = /^rgba\(\d+, \d+, \d+, 1\)$/;
const FADED = /^rgba\(\d+, \d+, \d+, 0\.4\)$/;
/** Undecided cells beside a curve (2.9 T6, CAS-757). */
const FAINT = /^rgba\(\d+, \d+, \d+, 0\.15\)$/;

/** A filled trace (fill toself). */
const filled = (t: Trace): boolean => t.fill === "toself";
/** A cells trace: filled, no outline. */
const cell = (t: Trace): boolean => filled(t) && (t.line as { width?: number } | undefined)?.width === 0;
/** An undecided cells trace (style colour at 0.4). */
const undecided = (t: Trace): boolean => cell(t) && FADED.test(String(t.fillcolor));
/** Undecided cells beside a curve: style colour at 0.15, out of the legend. */
const faint = (t: Trace): boolean => cell(t) && FAINT.test(String(t.fillcolor)) && t.showlegend === false;
/** Rectangles in a cells trace: 5 points each, null-separated. */
const rects = (t: Trace): number => ((t.x as unknown[]).length + 1) / 6;

/** "#rrggbb" as rgba() at `opacity`, as figure.ts writes it. */
function rgba(color: string, opacity: number): string {
  const n = Number.parseInt(color.slice(1, 7), 16);
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${opacity})`;
}

describe("regions", () => {
  it("draws the regions and statistics plots inline with fills, cells and sectors, and opens the graph view", async function () {
    this.timeout(300000);
    await openText(TEXT);
    await runAndWait();
    let last: [string, string][] = [];
    await browser
      .waitUntil(
        async () => {
          last = await states();
          return last.length === LINES && last.every(([, s]) => s !== "pending");
        },
        { timeout: DRAW_WAIT, interval: 500 },
      )
      .catch(() => {
        throw new Error(`the regions' figures never settled: ${JSON.stringify(last)}`);
      });
    for (const [line, state] of last) expect(`${line}:${state}`).toBe(`${line}:drawn`);

    // 1: plotarea: the filled polygon named by its value, fill at 0.4 beside f (T13); then f's two curves.
    const area = (await figure("inline:1")).data;
    expect(area.length).toBe(3);
    expect(area[0]).toMatchObject({ type: "scatter", mode: "lines", fill: "toself", name: "0.375", showlegend: true });
    expect(String(area[0]!.fillcolor)).toMatch(FADED);
    expect(area.slice(1).every((t) => !filled(t))).toBe(true);

    // 2: x + y < 1 on [-1, 1]^2 at steps 1: one decided cell (lower left) opaque, three undecided at 0.4.
    const ineq = (await figure("inline:2")).data;
    expect(ineq.length).toBe(2);
    expect(cell(ineq[0]!) && !undecided(ineq[0]!)).toBe(true);
    expect(ineq[0]!.x).toEqual([-1, 0, 0, -1, -1]);
    expect(ineq[0]!.y).toEqual([-1, -1, 0, 0, -1]);
    expect(undecided(ineq[1]!)).toBe(true);
    expect(ineq[1]!.fillcolor).toBe(rgba(String(ineq[0]!.fillcolor), 0.4));
    expect(rects(ineq[1]!)).toBe(3);

    // 3: plotimplicit: the curve, then its undecided cells (no decided ones), faint and out of the legend.
    const implicit = (await figure("inline:3")).data;
    expect(implicit.length).toBe(2);
    expect(implicit[0]).toMatchObject({ type: "scatter", mode: "lines" });
    expect(filled(implicit[0]!)).toBe(false);
    expect(faint(implicit[1]!)).toBe(true);
    expect(rects(implicit[1]!)).toBeGreaterThan(0);

    // 4: plotcontour at level 1/2: its curve and its faint undecided cells, both named "1/2", in the legend once.
    const contour = (await figure("inline:4")).data;
    expect(contour.length).toBe(2);
    expect(contour[0]).toMatchObject({ mode: "lines", name: "1/2" });
    expect(filled(contour[0]!)).toBe(false);
    expect(faint(contour[1]!)).toBe(true);
    expect(contour[1]!.name).toBe("1/2");
    expect(contour.filter((t) => t.showlegend === true && t.name === "1/2").length).toBe(1);

    // 5: plotdensity x + y on [0, 1]^2: four decided cells in bands 0, 52, 52, 104: three colours, opaque.
    const density = (await figure("inline:5")).data;
    expect(density.length).toBe(3);
    expect(density.every((t) => cell(t) && !undecided(t))).toBe(true);
    expect(density.map(rects)).toEqual([1, 2, 1]);
    expect(new Set(density.map((t) => t.fillcolor)).size).toBe(3);

    // 6: histogram: four filled bars (opaque), each between runs of merged edge segments; axesMode 3.
    const hist = await figure("inline:6");
    expect(hist.data.length).toBe(8);
    const bars = hist.data.filter(filled);
    expect(bars.length).toBe(4);
    for (const b of bars) expect(String(b.fillcolor)).toMatch(OPAQUE);
    expect(bars[0]!.x).toEqual([1, 2, 2, 1, 1]);
    for (const a of ["xaxis", "yaxis"] as const) {
      expect(axis(hist, a)).toMatchObject({ showline: true, mirror: true, ticks: "outside", zeroline: false });
    }

    // 7: bar_plot: three filled bars and their names as text; axesMode 2 (the y axis only).
    const bar = await figure("inline:7");
    expect(bar.data.length).toBe(6);
    expect(bar.data.filter(filled).length).toBe(3);
    expect(bar.data.filter((t) => t.mode === "text").map((t) => (t.text as string[])[0])).toEqual([
      "France",
      "Allemagne",
      "Suisse",
    ]);
    expect(axis(bar, "xaxis")).toMatchObject({ showline: false, showticklabels: false, zeroline: false });
    expect(axis(bar, "yaxis")).toMatchObject({ showline: true, ticks: "outside" });
    // The names' glyphs fit under the top (2.9 T6, CAS-756).
    const [by0, by1] = axis(bar, "yaxis").range as [number, number];
    const textYs = bar.data.filter((t) => t.mode === "text").flatMap((t) => (t.y as (number | null)[]).filter((v): v is number => v != null));
    const topText = Math.max(...textYs);
    expect(by1 - topText).toBeGreaterThanOrEqual(0.08 * (by1 - by0));

    // 8: pie: three filled sectors from the centre (the first 93.9°: 94 steps + the centre twice), labels; axes 0.
    const pie = await figure("inline:8");
    expect(pie.data.length).toBe(6);
    const sectors = pie.data.filter(filled);
    expect(sectors.length).toBe(3);
    for (const s of sectors) {
      const x = s.x as number[];
      expect([x[0], x[x.length - 1]]).toEqual([0, 0]);
      expect(String(s.fillcolor)).toMatch(OPAQUE);
    }
    expect((sectors[0]!.x as number[]).length).toBe(97);
    expect(pie.data.filter((t) => t.mode === "text").map((t) => (t.text as string[])[0])).toEqual([
      "France: 26.09%",
      "Allemagne: 52.17%",
      "Suisse: 21.74%",
    ]);
    expect(axis(pie, "xaxis").visible).toBe(false);
    expect(axis(pie, "yaxis")).toMatchObject({ visible: false, scaleanchor: "x", scaleratio: 1 });

    // 9: horizontal boxwhisker: whisker, the outlined box (no fill), median and whisker merged, the max point; axesMode 4.
    const box = await figure("inline:9");
    expect(box.data.length).toBe(4);
    expect(box.data[1]).toMatchObject({ mode: "lines", x: [3, -1, -1, 3, 3], y: [-2.5, -2.5, 2.5, 2.5, -2.5] });
    expect(box.data[1]!.fill).toBeUndefined();
    expect(box.data[1]!.fillcolor).toBeUndefined();
    expect(box.data[3]!.mode).toBe("markers");
    expect(axis(box, "xaxis")).toMatchObject({ showline: true, mirror: true, ticks: "outside" });
    expect(axis(box, "yaxis")).toMatchObject({ showline: true, mirror: true, ticks: "", showticklabels: false });

    // 10: scatterplot: three points sorted on x, merged into one marker trace.
    const scatter = (await figure("inline:10")).data;
    expect(scatter.length).toBe(1);
    expect(scatter[0]).toMatchObject({ mode: "markers", x: [0, null, 1, null, 2], y: [1, null, 2, null, 3] });

    // 11: linear_regression_plot: the points merged, then the line y = 2x - 1/3 (meta.line keeps its two points).
    const fit = (await figure("inline:11")).data;
    expect(fit.length).toBe(2);
    expect(fit[0]).toMatchObject({ mode: "markers", x: [0, null, 1, null, 2], y: [0, null, 1, null, 4] });
    const through = (fit[1]!.meta as { line: number[] }).line;
    const want = [0, -1 / 3, 1, 5 / 3];
    expect(through.length).toBe(4);
    through.forEach((v, k) => expect(Math.abs(v - want[k]!)).toBeLessThan(1e-9));

    await shoot("regions");
    // The pane shows about three rows: shoot the rest, three rows a shot.
    for (let line = 4; line <= LINES; line += 3) {
      await browser.execute(`document.querySelector('#results li.statement[data-line="${line}"]').scrollIntoView({ block: "start" });`);
      await shoot(`regions-${String(line).padStart(2, "0")}`);
    }
    await browser.execute(`document.querySelector('#results li.statement[data-line="1"]').scrollIntoView({ block: "start" });`);

    // A click on the inequation's figure opens the graph view on line 2: the same cells.
    await $('#results li.statement[data-line="2"] figure.graphic').click();
    await browser.waitUntil(async () => (await $("#graph").getAttribute("data-state")) === "drawn", {
      timeout: DRAW_WAIT,
      timeoutMsg: "#graph never drew line 2",
    });
    expect(await $("#graph-list").getValue()).toBe("2");
    const view = (await figure("view")).data;
    expect(view.length).toBe(2);
    expect(cell(view[0]!) && !undecided(view[0]!)).toBe(true);
    expect(undecided(view[1]!)).toBe(true);
    await shoot("graph-view-regions");
  });
});
