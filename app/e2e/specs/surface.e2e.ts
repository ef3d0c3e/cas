// Scenario 18, `surface` (CAS-DOC-62 §14, §15, §18): e2e/surface.cas, the 3D
// kinds. Every inline row is a PNG (`img`); asserts through `window.casGraphs`:
// the poles of 1/(x*y) and 1/x+y cut the meshes (no triangle across x = 0, nor
// y = 0 for the first, fewer triangles than a full grid), ln(x)+y's wire has no
// vertex at x < 0, the space curves' runs (2 across the pole of 1/t, 1 for the
// helix), frame_3d's three cones and shafts, and the camera from gl_quaternion.
// Then the graph view of 1/x+y is turned through `casGraphs.relayout` (no mouse):
// `casGraphs.camera()` follows and no cas/plot goes out (3D is never re-sampled).
// Shots: surface-inline.png (the pane), surface-inline-4..8.png (each of lines
// 4-8 scrolled to the top), surface.png (the turned view), surface-frame.png
// (frame_3d in the view). 2.9 T7: inline 3D 320 px high with no
// margin, four ticks and a 0.8 nearer camera; the view hovers one line and fits #graph;
// its scene has no Plotly hover label, and a plotly_hover shows the point in #graph-hover.

import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { $, browser, expect } from "@wdio/globals";
import { openText, runAndWait, shoot, twoFrames } from "../helpers";

const here = path.dirname(fileURLToPath(import.meta.url));
const TEXT = readFileSync(path.resolve(here, "../surface.cas"), "utf8").replace(/\n$/, "");
const LINES = TEXT.split("\n").length;
/** Plotly's import and eight inline 3D PNGs, one at a time, on a software GL. */
const DRAW_WAIT = 240000;

type Trace = Record<string, unknown>;
type Figure = { data: Trace[]; layout: Record<string, unknown> };
type Vec = { x: number; y: number; z: number };

/** `window.casGraphs.figures[key]` (a string script: e2e has no DOM lib). */
async function figure(key: string): Promise<Figure> {
  const f: unknown = await browser.execute(`return window.casGraphs.figures[${JSON.stringify(key)}] ?? null;`);
  if (f == null || !Array.isArray((f as Figure).data)) throw new Error(`casGraphs.figures["${key}"] is missing`);
  return f as Figure;
}

/** Each inline figure's `[line, state, holds an img]`. */
async function rows(): Promise<[string, string, boolean][]> {
  const got: unknown = await browser.execute(
    `return [...document.querySelectorAll("figure.graphic")].map((f) => [f.getAttribute("data-line"), f.getAttribute("data-state"), f.querySelector("img") != null]);`,
  );
  return got as [string, string, boolean][];
}

async function graphAttr(name: string): Promise<string | null> {
  const got: unknown = await browser.execute(`return document.querySelector("#graph")?.getAttribute(${JSON.stringify(name)}) ?? null;`);
  return got as string | null;
}

async function opened(line: number): Promise<void> {
  await browser.waitUntil(
    async () => (await graphAttr("data-state")) === "drawn" && (await $("#graph-list").getValue()) === String(line),
    { timeout: DRAW_WAIT, timeoutMsg: `#graph never drew line ${line}` },
  );
}

/** The surface traces (figure.ts puts `meta.rows` on each). */
function surfaces(f: Figure): Trace[] {
  return f.data.filter((t) => (t.meta as { rows?: number } | undefined)?.rows != null);
}

/**
 * A surface's drawn pieces as vertex lists: triangles of a mesh3d, segments
 * between consecutive non-null points of a wire; and the count a full grid has.
 */
function pieces(t: Trace): { at: Vec[][]; full: number } {
  const { rows: r, cols: c } = t.meta as { rows: number; cols: number };
  const x = t.x as (number | null)[];
  const y = t.y as (number | null)[];
  const z = t.z as (number | null)[];
  const v = (n: number): Vec => ({ x: x[n]!, y: y[n]!, z: z[n]! });
  if (t.type === "mesh3d") {
    const i = t.i as number[];
    const j = t.j as number[];
    const k = t.k as number[];
    return { at: i.map((a, n) => [v(a), v(j[n]!), v(k[n]!)]), full: 2 * (r - 1) * (c - 1) };
  }
  const at: Vec[][] = [];
  for (let n = 0; n + 1 < x.length; n++) if (x[n] != null && x[n + 1] != null) at.push([v(n), v(n + 1)]);
  return { at, full: r * (c - 1) + c * (r - 1) };
}

/** No piece has vertices on both sides of `axis` = 0. */
function uncut(at: Vec[][], axis: "x" | "y"): boolean {
  return at.every((p) => !(p.some((q) => q[axis] < 0) && p.some((q) => q[axis] > 0)));
}

/** The one scatter3d curve of a figure (no `meta`), and its run count (null separators + 1). */
function runs(f: Figure): number {
  const curves = f.data.filter((t) => t.type === "scatter3d" && t.meta == null);
  expect(curves.length).toBe(1);
  return (curves[0]!.x as (number | null)[]).filter((x) => x == null).length + 1;
}

function near(got: Vec, want: [number, number, number], eps: number): void {
  expect(Math.abs(got.x - want[0])).toBeLessThan(eps);
  expect(Math.abs(got.y - want[1])).toBeLessThan(eps);
  expect(Math.abs(got.z - want[2])).toBeLessThan(eps);
}

describe("surface", () => {
  it("draws the 3D kinds inline and turns the graph view's camera without cas/plot", async function () {
    this.timeout(480000);
    await openText(TEXT);
    await runAndWait();
    let last: [string, string, boolean][] = [];
    await browser
      .waitUntil(
        async () => {
          last = await rows();
          return last.length === LINES && last.every(([, s]) => s !== "pending");
        },
        { timeout: DRAW_WAIT, interval: 500 },
      )
      .catch(() => {
        throw new Error(`the figures never settled: ${JSON.stringify(last)}`);
      });
    // Every row a drawn PNG.
    for (const [line, state, img] of last) expect([line, state, img]).toEqual([line, "drawn", true]);
    await shoot("surface-inline");
    // Each inline PNG lies inside its own row, 320 px high, above the next row (CAS-759).
    const rects: unknown = await browser.execute(
      `return [...document.querySelectorAll("#results li.statement")].map((li) => { const i = li.querySelector("figure.graphic img"); const r = li.getBoundingClientRect(); const b = i?.getBoundingClientRect(); return [r.top, r.bottom, b?.top ?? null, b?.bottom ?? null, b?.height ?? null]; });`,
    );
    const boxes = rects as [number, number, number | null, number | null, number | null][];
    for (const [top, bottom, itop, ibottom, ih] of boxes) {
      if (itop == null) continue;
      expect(Math.abs(ih! - 320)).toBeLessThan(1);
      expect(itop).toBeGreaterThanOrEqual(top - 1);
      expect(ibottom!).toBeLessThanOrEqual(bottom + 1);
    }
    // Each 3D row of lines 4-8 at the top of the pane (CAS-761).
    for (let n = 4; n <= 8; n++) {
      await browser.execute(
        `document.querySelector('#results li.statement[data-line="${n}"]').scrollIntoView({ block: "start" });`,
      );
      await twoFrames();
      await shoot(`surface-inline-${n}`);
    }

    // Poles cut the meshes: 1/(x*y) along x = 0 and y = 0, 1/x+y along x = 0.
    for (const [line, axes] of [
      [1, ["x", "y"]],
      [2, ["x"]],
    ] as const) {
      const s = surfaces(await figure(`inline:${line}`));
      expect(s.length).toBe(1);
      const { at, full } = pieces(s[0]!);
      expect(at.length).toBeGreaterThan(0);
      expect(at.length).toBeLessThan(full);
      for (const axis of axes) expect(uncut(at, axis)).toBe(true);
    }
    // 1/(x*y): the z range from the bulk of the values (T13), finite and bounded.
    const zr = ((await figure("inline:1")).layout.scene as { zaxis: { range?: [number, number] } }).zaxis.range;
    expect(zr).toBeDefined();
    expect(zr!.every((v) => Number.isFinite(v) && Math.abs(v) < 1e3)).toBe(true);
    // ln(x)+y: a wire with holes over x < 0.
    const ln = surfaces(await figure("inline:3"));
    expect(ln.length).toBe(1);
    expect(ln[0]!.type).toBe("scatter3d");
    const lx = (ln[0]!.x as (number | null)[]).filter((x): x is number => x != null);
    expect(lx.length).toBeGreaterThan(0);
    expect(lx.every((x) => x >= 0)).toBe(true);
    // The parametric surface.
    expect(surfaces(await figure("inline:4")).length).toBe(1);
    // Space curves: [t, 1/t, t] breaks at t = 0; the helix is one run.
    expect(runs(await figure("inline:5"))).toBe(2);
    expect(runs(await figure("inline:6"))).toBe(1);
    // frame_3d: three vectors, each a shaft and a cone.
    const frame = await figure("inline:7");
    expect(frame.data.filter((t) => t.type === "cone").length).toBe(3);
    expect(frame.data.filter((t) => t.type === "scatter3d" && t.mode === "lines").length).toBeGreaterThanOrEqual(3);
    // gl_quaternion = [0, 0, 0, 1]: the identity camera, down z with y up, 0.8 nearer inline.
    const cam = (await figure("inline:8")).layout.scene as { camera?: { eye: Vec; up: Vec } };
    expect(cam.camera).toBeDefined();
    near(cam.camera!.eye, [0, 0, 1.6], 1e-9);
    near(cam.camera!.up, [0, 1, 0], 1e-9);
    // Inline 3D: 320 px high, no margin, four ticks an axis.
    const small = (await figure("inline:2")).layout;
    expect(small).toMatchObject({ height: 320, margin: { l: 0, r: 0, t: 0, b: 0 } });
    const axes = small.scene as Record<string, Record<string, unknown>>;
    for (const a of ["xaxis", "yaxis", "zaxis"]) expect(axes[a]!.nticks).toBe(4);

    // The graph view of 1/x+y, turned: the seam's camera follows, nothing is re-sampled.
    await $('#results li.statement[data-line="2"] figure.graphic').click();
    await opened(2);
    // The view: a one-line hover on the surface; the plot fits inside the graph pane.
    const view = await figure("view");
    const hovered = surfaces(view);
    expect(hovered.length).toBe(1);
    expect(hovered[0]!.hovertemplate).toBe("(%{x:.4g}, %{y:.4g}, %{z:.4g})<extra></extra>");
    const fits: unknown = await browser.execute(`
      const pane = document.querySelector("#graph").getBoundingClientRect();
      const svgs = [...document.querySelectorAll("#graph .main-svg")].map((e) => e.getBoundingClientRect());
      return svgs.length > 0 && svgs.every((r) => r.left >= pane.left - 1 && r.top >= pane.top - 1 && r.right <= pane.right + 1 && r.bottom <= pane.bottom + 1);
    `);
    expect(fits).toBe(true);
    // Plotly's 3D label is off in the view; a hover shows the point in #graph-hover, inside #graph.
    expect((view.layout.scene as Record<string, unknown>).hovermode).toBe(false);
    const readout: unknown = await browser.execute(`
      document.querySelector("#graph .plot").emit("plotly_hover", { points: [{ x: 0.5, y: 0.25, z: 1.125 }] });
      const box = document.querySelector("#graph-hover");
      const pane = document.querySelector("#graph").getBoundingClientRect();
      const r = box.getBoundingClientRect();
      return {
        text: box.textContent,
        hidden: box.hidden,
        shown: getComputedStyle(box).display !== "none" && r.width > 0 && r.height > 0,
        inside: r.left >= pane.left - 1 && r.top >= pane.top - 1 && r.right <= pane.right + 1 && r.bottom <= pane.bottom + 1,
      };
    `);
    expect(readout).toEqual({ text: "(0.5, 0.25, 1.125)", hidden: false, shown: true, inside: true });
    const gone: unknown = await browser.execute(`
      document.querySelector("#graph .plot").emit("plotly_unhover", {});
      const box = document.querySelector("#graph-hover");
      return { text: box.textContent, hidden: box.hidden, display: getComputedStyle(box).display };
    `);
    expect(gone).toEqual({ text: "", hidden: true, display: "none" });
    const eye = { x: 1.6, y: -1.2, z: 0.9 };
    const error: unknown = await browser.executeAsync(
      (update: Record<string, unknown>, done: (error: string | null) => void) => {
        const g = (globalThis as unknown as { casGraphs: { relayout(update: Record<string, unknown>): Promise<void> } })
          .casGraphs;
        g.relayout(update).then(
          () => done(null),
          (e: unknown) => done(String(e)),
        );
      },
      { "scene.camera": { eye } },
    );
    if (error != null) throw new Error(`relayout failed: ${String(error)}`);
    const live: unknown = await browser.execute("return window.casGraphs.camera();");
    expect(live).not.toBeNull();
    near((live as { eye: Vec }).eye, [eye.x, eye.y, eye.z], 1e-6);
    expect(await browser.execute("return window.casGraphs.requests;")).toEqual([]);
    await shoot("surface");

    // frame_3d in the view.
    await $("#graph-list").selectByAttribute("value", "7");
    await opened(7);
    expect(await browser.execute("return window.casGraphs.requests;")).toEqual([]);
    await shoot("surface-frame");
  });
});
