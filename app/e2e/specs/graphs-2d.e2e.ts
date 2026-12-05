// Scenario 15, `graphs-2d` (CAS-DOC-62 §14, §15, §18): the 2D gallery
// e2e/graphs2d.cas, one statement per line, drawn inline. Asserts what was handed
// to Plotly through `window.casGraphs`: trace types, the null gap at a pole,
// colours, dashes, widths, legend names, annotation arrows (inside the window), point labels and
// text positions, the axis settings; then a click on a figure opens the graph view.
// 2.9 T7: row 17's axis titles clear the tick labels; row 18's colour is on the
// zero line and its unit sets no ticks.
// Expected values follow crates/cas-core (plot/options.rs WORDS, colour.rs style,
// plot/lines.rs, plot/proba.rs, plot/tests.rs proba_shape) and the cas-giac rows.

import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { $, browser, expect } from "@wdio/globals";
import { openText, runAndWait, shoot } from "../helpers";

const here = path.dirname(fileURLToPath(import.meta.url));
const TEXT = readFileSync(path.resolve(here, "../graphs2d.cas"), "utf8").replace(/\n$/, "");
const LINES = TEXT.split("\n").length;
/** Plotly's import and eighteen inline plots, one at a time. */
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

function annotations(f: Figure): Trace[] {
  return (f.layout.annotations as Trace[] | undefined) ?? [];
}

function axis(f: Figure, name: "xaxis" | "yaxis"): Record<string, unknown> {
  return f.layout[name] as Record<string, unknown>;
}

describe("graphs-2d", () => {
  it("draws the 2D gallery inline with its styles, marks and axes, and opens the graph view", async function () {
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
        throw new Error(`the gallery's figures never settled: ${JSON.stringify(last)}`);
      });
    for (const [line, state] of last) expect(`${line}:${state}`).toBe(`${line}:drawn`);

    // 1: 1/x over [-2, 2]: one scatter, the runs split by a null at the pole, no segment across it.
    const pole = (await figure("inline:1")).data;
    expect(pole.length).toBe(1);
    expect(pole[0]!.type).toBe("scatter");
    expect(pole[0]!.mode).toBe("lines");
    expect(pole[0]!.connectgaps).toBe(false);
    const px = pole[0]!.x as (number | null)[];
    expect(px.includes(null)).toBe(true);
    expect(px.some((x) => x != null && x < 0)).toBe(true);
    expect(px.some((x) => x != null && x > 0)).toBe(true);
    for (let k = 0; k + 1 < px.length; k++) {
      const [a, b] = [px[k], px[k + 1]];
      if (a != null && b != null) expect(a < 0 && b > 0).toBe(false);
    }
    // The y range from the bulk of the values (T13): finite, around [-1, 1], not the pole's spikes.
    const poleY = axis(await figure("inline:1"), "yaxis");
    expect(poleY.autorange).toBe(false);
    const [ylo, yhi] = poleY.range as [number, number];
    expect(ylo).toBeGreaterThanOrEqual(-50);
    expect(yhi).toBeLessThanOrEqual(50);
    expect(ylo).toBeLessThanOrEqual(-1);
    expect(yhi).toBeGreaterThanOrEqual(1);

    // 2-6, 8: curves (plotparam, plotpolar, plotseq, plotlist, bezier, plotode) as scatter lines.
    for (const line of [2, 3, 4, 5, 6, 8]) {
      const data = (await figure(`inline:${line}`)).data;
      expect(data.length).toBeGreaterThanOrEqual(1);
      for (const t of data) expect(`${line}:${t.type}`).toBe(`${line}:scatter`);
    }
    // bezier: 101 samples in one run (cas-giac rows).
    const bezier = (await figure("inline:6")).data[0]!;
    expect((bezier.x as unknown[]).filter((x) => x != null).length).toBe(101);

    // 7: plotfield's slopes are vectors: annotation arrows, no traces.
    const field = await figure("inline:7");
    expect(annotations(field).length).toBeGreaterThanOrEqual(1);
    for (const a of annotations(field)) expect(a).toMatchObject({ arrowhead: 2, axref: "x", ayref: "y" });
    // Every arrow inside the window (2.9 T6, CAS-756).
    const [fx0, fx1] = axis(field, "xaxis").range as [number, number];
    const [fy0, fy1] = axis(field, "yaxis").range as [number, number];
    for (const a of annotations(field)) {
      for (const v of [a.x, a.ax] as number[]) expect(v >= fx0 && v <= fx1).toBe(true);
      for (const v of [a.y, a.ay] as number[]) expect(v >= fy0 && v <= fy1).toBe(true);
    }

    // 9: a red, dashed, 3 px curve named "f" in the legend box.
    const named = await figure("inline:9");
    expect(named.data.length).toBe(1);
    expect(named.data[0]).toMatchObject({ name: "f", showlegend: true });
    expect(named.data[0]!.line).toEqual({ color: "#ff0000", width: 3, dash: "dash" });
    expect(named.layout.showlegend).toBe(true);

    // 10: axes = 0 hides both axes.
    const bare = await figure("inline:10");
    expect(axis(bare, "xaxis").visible).toBe(false);
    expect(axis(bare, "yaxis").visible).toBe(false);

    // 11: frame_2d: the two unit vectors as arrows from the origin.
    const frame = await figure("inline:11");
    expect(frame.data.length).toBe(0);
    const arrows = annotations(frame);
    expect(arrows.length).toBe(2);
    expect(arrows[0]).toMatchObject({ x: 1, y: 0, ax: 0, ay: 0, axref: "x", ayref: "y", arrowhead: 2, showarrow: true });
    expect(arrows[1]).toMatchObject({ x: 0, y: 1, ax: 0, ay: 0 });

    // 12: a list of two plots: two graphics, one trace each (never merged across graphics).
    const pair = (await figure("inline:12")).data;
    expect(pair.length).toBe(2);
    for (const t of pair) expect(t.type).toBe("scatter");

    // 13: plotproba with gl_shownames: points labelled by their legends at their quadrants
    // (A:1/2 quadrant 3, B quadrant 4; plot/tests.rs proba_shape), two arrows, axes hidden.
    const proba = await figure("inline:13");
    const points = proba.data.filter((t) => t.mode === "markers+text");
    expect(points.length).toBe(2);
    expect(points[0]).toMatchObject({ text: ["A:1/2"], textposition: "bottom left", showlegend: false });
    expect(points[1]).toMatchObject({ text: ["B"], textposition: "bottom right", showlegend: false });
    expect((points[0]!.marker as { symbol: string }).symbol).toBe("x");
    expect(annotations(proba).length).toBe(2);
    expect(axis(proba, "xaxis").visible).toBe(false);

    // 14: text in each quadrant, one graphic each.
    const texts = (await figure("inline:14")).data;
    expect(texts.map((t) => t.mode)).toEqual(["text", "text", "text", "text"]);
    expect(texts.map((t) => t.text)).toEqual([["q1"], ["q2"], ["q3"], ["q4"]]);
    expect(texts.map((t) => t.textposition)).toEqual(["top right", "top left", "bottom left", "bottom right"]);

    // 15: LineHorz(1): a red dashed line y = 1 clipped to its window x in [-5, 5].
    const horz = (await figure("inline:15")).data;
    expect(horz.length).toBe(1);
    expect(horz[0]).toMatchObject({ type: "scatter", mode: "lines", x: [-5, 5], y: [1, 1], meta: { line: [0, 1, 1, 1] } });
    expect(horz[0]!.line).toEqual({ color: "#ff0000", width: 1, dash: "dash" });

    // 16: Line(...) is a segment, dash-dot-dot at 2 px.
    const seg = (await figure("inline:16")).data;
    expect(seg.length).toBe(1);
    expect(seg[0]).toMatchObject({ type: "scatter", mode: "lines", x: [-1, 1], y: [-2, 2] });
    expect(seg[0]!.line).toMatchObject({ width: 2, dash: "6px,3px,2px,3px,2px,3px" });

    // 17: title, axis names from labels (standing off the ticks), equal units.
    const titled = await figure("inline:17");
    expect(titled.layout.title).toEqual({ text: "T" });
    expect(axis(titled, "xaxis")).toMatchObject({ automargin: true, title: { text: "a", standoff: 8 } });
    expect(axis(titled, "yaxis")).toMatchObject({ automargin: true, title: { text: "b", standoff: 8 } });
    expect(axis(titled, "yaxis")).toMatchObject({ scaleanchor: "x", scaleratio: 1 });
    // In the drawn SVG no axis title overlaps a tick label.
    const overlaps: unknown = await browser.execute(`
      const svg = document.querySelector('#results li.statement[data-line="17"] figure.graphic');
      const rects = (sel) => [...svg.querySelectorAll(sel)].map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0 && r.height > 0);
      const titles = rects(".xtitle, .ytitle");
      const ticks = rects(".xtick text, .ytick text");
      const hit = (a, b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
      return { titles: titles.length, ticks: ticks.length, hits: titles.flatMap((t) => ticks.filter((k) => hit(t, k))).length };
    `);
    expect(overlaps).toMatchObject({ titles: 2, hits: 0 });
    expect((overlaps as { ticks: number }).ticks).toBeGreaterThan(0);

    // 18: x axis colour (on the zero line, no border) and unit (no tick spacing), y axis name.
    const styled = await figure("inline:18");
    expect(axis(styled, "xaxis")).toMatchObject({ tickcolor: "#ff0000", tickfont: { color: "#ff0000" } });
    expect(axis(styled, "xaxis").dtick).toBeUndefined();
    expect(axis(styled, "xaxis").showline).not.toBe(true);
    expect(axis(styled, "yaxis").zerolinecolor).toBe("#ff0000");
    expect(axis(styled, "yaxis").title).toEqual({ text: "v", standoff: 8 });
    const xticks: unknown = await browser.execute(`
      const box = document.querySelector('#results li.statement[data-line="18"] figure.graphic .main-svg').getBoundingClientRect();
      return [...document.querySelectorAll('#results li.statement[data-line="18"] figure.graphic .xtick text')]
        .map((e) => e.getBoundingClientRect())
        .filter((r) => r.width > 0 && r.left >= box.left - 1 && r.right <= box.right + 1).length;
    `);
    expect(xticks as number).toBeGreaterThanOrEqual(3);
    await shoot("graphs-2d");
    // The pane shows about three rows: shoot the rest of the gallery, three rows a shot.
    for (let line = 4; line <= LINES; line += 3) {
      await browser.execute(`document.querySelector('#results li.statement[data-line="${line}"]').scrollIntoView({ block: "start" });`);
      await shoot(`graphs-2d-${String(line).padStart(2, "0")}`);
    }
    await browser.execute(`document.querySelector('#results li.statement[data-line="1"]').scrollIntoView({ block: "start" });`);

    // A click on the first figure opens the graph view on line 1.
    await $('#results li.statement[data-line="1"] figure.graphic').click();
    await browser.waitUntil(async () => (await $("#graph").getAttribute("data-state")) === "drawn", {
      timeout: DRAW_WAIT,
      timeoutMsg: "#graph never drew line 1",
    });
    expect(await $("#graph-list").getValue()).toBe("1");
    const view = await figure("view");
    expect(view.data[0]!.type).toBe("scatter");
    expect((view.data[0]!.x as unknown[]).includes(null)).toBe(true);
    await shoot("graph-view-2d");
  });
});
