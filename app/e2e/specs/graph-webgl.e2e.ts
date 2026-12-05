// Scenario 14, `graph-webgl` (CAS-DOC-62 §13-§15, §18): a 2D curve and a filled
// 3D surface drawn inline (the 2D a live plot, the 3D a PNG), then in the graph
// view; the 3D scene must hold a live WebGL context whose read-back image is not
// one flat colour, with no CSP violation. Asserts through `window.casGraphs`.
// Sorts first among the graph specs, so a WebGL failure shows once.

import { $, $$, browser, expect } from "@wdio/globals";
import { openText, runAndWait, shoot } from "../helpers";

const TEXT = "plotfunc(x^2, x = -2 .. 2)\nplot3d(x^2 - y^2, x = -1 .. 1, y = -1 .. 1, display = filled)";
/** Drawing goes through Plotly's import and, for 3D, a software GL: longer than WAIT. */
const DRAW_WAIT = 60000;

type Trace = Record<string, unknown>;

/** `window.casGraphs.figures[key].data` (a string script: e2e has no DOM lib). */
async function traces(key: string): Promise<Trace[]> {
  const data: unknown = await browser.execute(
    `const f = window.casGraphs.figures[${JSON.stringify(key)}]; return f == null ? null : f.data;`,
  );
  if (!Array.isArray(data)) throw new Error(`casGraphs.figures["${key}"] is missing`);
  return data as Trace[];
}

async function graphState(): Promise<string | null> {
  return $("#graph").getAttribute("data-state");
}

describe("graph-webgl", () => {
  it("draws a curve and a surface inline and in the graph view, with live WebGL", async function () {
    this.timeout(240000);
    await openText(TEXT);
    await runAndWait();
    await browser.waitUntil(async () => (await $$('figure.graphic[data-state="drawn"]').length) === 2, {
      timeout: DRAW_WAIT,
      timeoutMsg: "the two inline graphics were never drawn",
    });

    // Line 1: one scatter trace on y = x^2 over [-2, 2].
    const curve = await traces("inline:1");
    expect(curve.length).toBe(1);
    expect(curve[0]!.type).toBe("scatter");
    const xs = curve[0]!.x as (number | null)[];
    const ys = curve[0]!.y as (number | null)[];
    let count = 0;
    for (let k = 0; k < xs.length; k++) {
      const x = xs[k];
      const y = ys[k];
      if (x == null || y == null) continue;
      count++;
      expect(x).toBeGreaterThanOrEqual(-2);
      expect(x).toBeLessThanOrEqual(2);
      expect(Math.abs(y - x * x)).toBeLessThan(1e-6);
    }
    expect(count).toBeGreaterThanOrEqual(20);

    // Line 2: a PNG in the row, from a mesh3d of z = x^2 - y^2 with two triangles per cell.
    expect(await $('#results li.statement[data-line="2"] figure.graphic img').isExisting()).toBe(true);
    const mesh = (await traces("inline:2")).find((t) => t.type === "mesh3d");
    if (mesh == null) throw new Error("inline:2 has no mesh3d trace");
    const meta = mesh.meta as { rows: number; cols: number };
    const mx = mesh.x as number[];
    const my = mesh.y as number[];
    const mz = mesh.z as number[];
    expect(mx.length).toBe(meta.rows * meta.cols);
    expect((mesh.i as number[]).length).toBe(2 * (meta.rows - 1) * (meta.cols - 1));
    for (let k = 0; k < mx.length; k++) expect(Math.abs(mz[k]! - (mx[k]! ** 2 - my[k]! ** 2))).toBeLessThan(1e-6);

    // The curve in the graph view.
    await $('#results li.statement[data-line="1"] figure.graphic').click();
    await browser.waitUntil(async () => (await graphState()) === "drawn", {
      timeout: DRAW_WAIT,
      timeoutMsg: "#graph never drew line 1",
    });
    const view2d = await traces("view");
    expect(view2d[0]!.type).toBe("scatter");
    await shoot("graph-curve");

    // The surface in the graph view, and the WebGL proof.
    await $("#graph-list").selectByAttribute("value", "2");
    await browser.waitUntil(
      async () => (await graphState()) === "drawn" && (await traces("view")).some((t) => t.type === "mesh3d"),
      { timeout: DRAW_WAIT, timeoutMsg: "#graph never drew line 2" },
    );
    // The camera fitted to the scene area (CAS-770): |eye| = base·max(1, 1.1·h/w), base 2
    // (a quaternion camera) or Plotly's default 1.25·√3.
    const fitted: unknown = await browser.execute(
      `const f = document.querySelector("#graph .plot")._fullLayout;
      const m = f.margin;
      return { cam: window.casGraphs.camera(), w: f.width - m.l - m.r, h: f.height - m.t - m.b };`,
    );
    const { cam, w, h } = fitted as { cam: { eye: { x: number; y: number; z: number } } | null; w: number; h: number };
    expect(cam).not.toBeNull();
    const s = Math.max(1, (1.1 * h) / w);
    const base = Math.hypot(cam!.eye.x, cam!.eye.y, cam!.eye.z) / s;
    console.log("view camera: |eye|", base * s, "scene", w, "x", h, "s", s);
    const rel = Math.min(Math.abs(base - 2) / 2, Math.abs(base - 1.25 * Math.sqrt(3)) / (1.25 * Math.sqrt(3)));
    expect(rel).toBeLessThan(1e-6);
    const proof: unknown = await browser.executeAsync((done: (result: unknown) => void) => {
      const g = (globalThis as unknown as { casGraphs: { prove(): Promise<void>; webgl: unknown; csp: string[] } })
        .casGraphs;
      g.prove().then(
        () => done({ error: null, webgl: g.webgl, csp: g.csp }),
        (e: unknown) => done({ error: String(e), webgl: g.webgl, csp: g.csp }),
      );
    });
    const { error, webgl, csp } = proof as {
      error: string | null;
      webgl: { renderer: string | null; colours: number | null };
      csp: string[];
    };
    console.log("webgl renderer:", webgl.renderer, "colours:", webgl.colours);
    expect(error).toBeNull();
    expect(webgl.renderer).not.toBeNull();
    expect(webgl.colours ?? 0).toBeGreaterThan(16);
    expect(csp).toEqual([]);
    await shoot("graph-webgl");
  });
});
