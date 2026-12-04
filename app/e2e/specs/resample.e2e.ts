// Scenario 17, `resample` (CAS-DOC-62 §16, §18): e2e/resample.cas in the graph
// view, zoomed through `window.casGraphs.relayout` (Plotly.relayout in the page; no
// mouse). Each zoom waits on `#graph[data-state="fresh"]` with its `data-seq`
// (C0157), then asserts through the seam: one cas/plot with that window, applied,
// and 1/x re-sampled inside it, denser than the run's samples, its pole gap kept;
// two relayouts inside the debounce send one request; a pan of plotparam (a
// view-only command) keeps its trace data and changes only the axis ranges; Reset
// closes the view.

import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { $, browser, expect } from "@wdio/globals";
import { WAIT, openText, runAndWait, shoot } from "../helpers";

const here = path.dirname(fileURLToPath(import.meta.url));
const TEXT = readFileSync(path.resolve(here, "../resample.cas"), "utf8").replace(/\n$/, "");
const LINES = TEXT.split("\n").length;
/** Plotly's import and the inline plots, one at a time. */
const DRAW_WAIT = 120000;

type Trace = Record<string, unknown>;
type Figure = { data: Trace[]; layout: Record<string, unknown> };
type Request = { seq: number; ids: number[]; window: { x: [number, number]; y?: [number, number] }; outcome: string };

/** `window.casGraphs.figures[key]` (a string script: e2e has no DOM lib). */
async function figure(key: string): Promise<Figure> {
  const f: unknown = await browser.execute(`return window.casGraphs.figures[${JSON.stringify(key)}] ?? null;`);
  if (f == null || !Array.isArray((f as Figure).data)) throw new Error(`casGraphs.figures["${key}"] is missing`);
  return f as Figure;
}

async function requests(): Promise<Request[]> {
  const got: unknown = await browser.execute("return window.casGraphs.requests;");
  return got as Request[];
}

/** Each inline figure's `[line, state]`. */
async function states(): Promise<[string, string][]> {
  const got: unknown = await browser.execute(
    `return [...document.querySelectorAll("figure.graphic")].map((f) => [f.getAttribute("data-line"), f.getAttribute("data-state")]);`,
  );
  return got as [string, string][];
}

/** `Plotly.relayout` of the graph view with each update in turn, through the seam. */
async function relayout(...updates: Record<string, unknown>[]): Promise<void> {
  const error: unknown = await browser.executeAsync(
    (list: Record<string, unknown>[], done: (error: string | null) => void) => {
      const g = (
        globalThis as unknown as { casGraphs: { relayout(update: Record<string, unknown>): Promise<void> } }
      ).casGraphs;
      let chain = Promise.resolve();
      for (const update of list) chain = chain.then(() => g.relayout(update));
      chain.then(
        () => done(null),
        (e: unknown) => done(String(e)),
      );
    },
    updates,
  );
  if (error != null) throw new Error(`relayout failed: ${String(error)}`);
}

async function graphAttr(name: string): Promise<string | null> {
  const got: unknown = await browser.execute(`return document.querySelector("#graph")?.getAttribute(${JSON.stringify(name)}) ?? null;`);
  return got as string | null;
}

/** Waits for `#graph[data-state="fresh"][data-seq="<seq>"]`. */
async function fresh(seq: number, what: string): Promise<void> {
  let last = "";
  await browser
    .waitUntil(
      async () => {
        const state = await graphAttr("data-state");
        const at = await graphAttr("data-seq");
        last = `state ${state} seq ${at} note ${JSON.stringify(await $("#graph-note").getText())}`;
        return state === "fresh" && at === String(seq);
      },
      { timeout: WAIT, interval: 100 },
    )
    .catch(async () => {
      throw new Error(`${what}: #graph never fresh at seq ${seq} (${last}); requests ${JSON.stringify(await requests())}`);
    });
}

async function opened(line: number): Promise<void> {
  await browser.waitUntil(
    async () => (await graphAttr("data-state")) === "drawn" && (await $("#graph-list").getValue()) === String(line),
    { timeout: DRAW_WAIT, timeoutMsg: `#graph never drew line ${line}` },
  );
}

/** The non-null x samples of the view's first trace. */
function samples(f: Figure): number[] {
  return (f.data[0]!.x as (number | null)[]).filter((x): x is number => x != null);
}

function expectWindow(request: Request, x: [number, number], y: [number, number]): void {
  expect(request.window.x[0]).toBeCloseTo(x[0], 9);
  expect(request.window.x[1]).toBeCloseTo(x[1], 9);
  expect(request.window.y![0]).toBeCloseTo(y[0], 9);
  expect(request.window.y![1]).toBeCloseTo(y[1], 9);
}

describe("resample", () => {
  it("re-samples the graph view's zoom through cas/plot", async function () {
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
        throw new Error(`the figures never settled: ${JSON.stringify(last)}`);
      });
    await $('#results li.statement[data-line="1"] figure.graphic').click();
    await opened(1);
    expect(await requests()).toEqual([]);

    // 1/x over [-2, 2], zoomed to x in [0.25, 1.5].
    const before = await figure("view");
    const inside = samples(before).filter((x) => x >= 0.25 && x <= 1.5).length;
    await shoot("resample-before");
    await relayout({ "xaxis.range": [0.25, 1.5], "yaxis.range": [0, 5] });
    await fresh(1, "zoom to [0.25, 1.5]");
    let sent = await requests();
    expect(sent.length).toBe(1);
    expect(sent[0]).toMatchObject({ seq: 1, outcome: "applied" });
    expect(sent[0]!.ids.length).toBeGreaterThanOrEqual(1);
    expectWindow(sent[0]!, [0.25, 1.5], [0, 5]);
    const zoomed = samples(await figure("view"));
    for (const x of zoomed) expect(x >= 0.25 - 1e-9 && x <= 1.5 + 1e-9).toBe(true);
    expect(zoomed.length).toBeGreaterThan(inside);
    await shoot("resample");

    // Across the pole: the gap (a null between the runs) is kept.
    await relayout({ "xaxis.range": [-0.5, 0.5], "yaxis.range": [-10, 10] });
    await fresh(2, "zoom to [-0.5, 0.5]");
    sent = await requests();
    expect(sent.length).toBe(2);
    expect(sent[1]).toMatchObject({ seq: 2, outcome: "applied" });
    expectWindow(sent[1]!, [-0.5, 0.5], [-10, 10]);
    const pole = (await figure("view")).data[0]!.x as (number | null)[];
    expect(pole.includes(null)).toBe(true);
    expect(pole.some((x) => x != null && x < 0)).toBe(true);
    expect(pole.some((x) => x != null && x > 0)).toBe(true);
    for (let k = 0; k + 1 < pole.length; k++) {
      const [a, b] = [pole[k], pole[k + 1]];
      if (a != null && b != null) expect(a < 0 && b > 0).toBe(false);
    }

    // Two relayouts inside the 300 ms debounce: one request, the second window.
    await relayout({ "xaxis.range": [0.5, 1], "yaxis.range": [0, 3] }, { "xaxis.range": [1, 2], "yaxis.range": [0, 2] });
    await fresh(3, "two relayouts");
    sent = await requests();
    expect(sent.length).toBe(3);
    expect(sent[2]).toMatchObject({ seq: 3, outcome: "applied" });
    expectWindow(sent[2]!, [1, 2], [0, 2]);

    // plotparam answers with the same items: a pan changes only the axis ranges.
    await $("#graph-list").selectByAttribute("value", "2");
    await opened(2);
    const arc = await figure("view");
    const xr = (arc.layout.xaxis as { range: [number, number] }).range;
    const yr = (arc.layout.yaxis as { range: [number, number] }).range;
    const panned: [[number, number], [number, number]] = [
      [xr[0] + 0.25, xr[1] + 0.25],
      [yr[0] + 0.25, yr[1] + 0.25],
    ];
    await relayout({ "xaxis.range": panned[0], "yaxis.range": panned[1] });
    await fresh(4, "pan of plotparam");
    sent = await requests();
    expect(sent.length).toBe(4);
    expect(sent[3]).toMatchObject({ seq: 4, outcome: "applied" });
    expectWindow(sent[3]!, panned[0], panned[1]);
    const moved = await figure("view");
    expect(moved.data.map((t) => [t.x, t.y])).toEqual(arc.data.map((t) => [t.x, t.y]));
    const mx = (moved.layout.xaxis as { range: number[] }).range;
    expect(mx[0]).toBeCloseTo(panned[0][0], 9);
    expect(mx[1]).toBeCloseTo(panned[0][1], 9);

    // Reset closes the graph view.
    await $("#reset").click();
    await browser.waitUntil(
      async () => {
        const hidden: unknown = await browser.execute(`return document.querySelector("#graph").hidden;`);
        return hidden === true;
      },
      { timeout: WAIT, timeoutMsg: "Reset never closed the graph view" },
    );
  });
});
