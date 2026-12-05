// Scenario 19, `export` (CAS-DOC-62 §17, §18): a 2D plot and a 3D one. The 2D
// one in the graph view exports to SVG (an `<svg` file with Plotly's
// scatterlayer) and to PNG (the signature, IHDR at the view's _fullLayout size);
// on the 3D one #export-svg is disabled with its title and PNG still exports.
// Targets come from CAS_APP_PICK_SVG / CAS_APP_PICK_PNG (the job sets them).
// Waits on #graph's data-export and data-state only. Shots: export.png, and the
// exported files as decoded in the page (CAS-761): export-svg.png, export-png.png
// (2D), export-png-3d.png.

import { existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import path from "node:path";
import { $, browser, expect } from "@wdio/globals";
import { openText, runAndWait, shoot } from "../helpers";

const TEXT = "plotfunc(sin(x), x = -5 .. 5)\nplot3d(x^2 - y^2, x = -1 .. 1, y = -1 .. 1, display = filled)";
/** Plotly's import and a 3D draw on a software GL. */
const DRAW_WAIT = 120000;
const PNG_SIGNATURE = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

function target(name: string): string {
  const file = process.env[name];
  if (file == null || file === "") throw new Error(`${name} is not set`);
  mkdirSync(path.dirname(file), { recursive: true });
  return file;
}

async function graphAttr(name: string): Promise<string | null> {
  const got: unknown = await browser.execute(
    `return document.querySelector("#graph")?.getAttribute(${JSON.stringify(name)}) ?? null;`,
  );
  return got as string | null;
}

async function opened(line: number): Promise<void> {
  await browser.waitUntil(
    async () => (await graphAttr("data-state")) === "drawn" && (await $("#graph-list").getValue()) === String(line),
    { timeout: DRAW_WAIT, timeoutMsg: `#graph never drew line ${line}` },
  );
}

/** Clicks `#export-<format>` and waits for the next data-export; deletes `file` first. */
async function exported(format: "svg" | "png", file: string): Promise<Buffer> {
  rmSync(file, { force: true });
  const before = (await graphAttr("data-export")) ?? "none 0";
  const next = Number(before.split(" ")[1]) + 1;
  await $(`#export-${format}`).click();
  await browser.waitUntil(async () => (await graphAttr("data-export"))?.endsWith(` ${next}`) === true, {
    timeout: DRAW_WAIT,
    timeoutMsg: `#graph never got export ${next}`,
  });
  expect(await graphAttr("data-export")).toBe(`${format} ${next}`);
  expect(existsSync(file)).toBe(true);
  return readFileSync(file);
}

/** Shows `bytes` as a full-window `<img>` over the app, waits until it decodes, shoots `name`, removes it. */
async function shootFile(bytes: Buffer, mime: "image/svg+xml" | "image/png", name: string): Promise<void> {
  const url = `data:${mime};base64,${bytes.toString("base64")}`;
  await browser.execute(
    `const img = document.createElement("img");
    img.id = "e2e-export-shot";
    img.src = arguments[0];
    img.style.cssText = "position: fixed; inset: 0; width: 100vw; height: 100vh; object-fit: contain; background: white; z-index: 2147483647;";
    document.body.append(img);`,
    url,
  );
  await browser.waitUntil(
    async () => {
      const decoded: unknown = await browser.execute(
        `const img = document.querySelector("#e2e-export-shot"); return img != null && img.complete && img.naturalWidth > 0;`,
      );
      return decoded === true;
    },
    { timeout: DRAW_WAIT, timeoutMsg: `${name}: the exported ${mime} never decoded` },
  );
  await shoot(name);
  await browser.execute(`document.querySelector("#e2e-export-shot")?.remove();`);
}

function isPng(bytes: Buffer): void {
  expect(Array.from(bytes.subarray(0, 8))).toEqual(PNG_SIGNATURE);
  expect(bytes.length).toBeGreaterThan(1000);
}

describe("export", () => {
  it("exports the graph view to SVG and PNG, and 3D to PNG only", async function () {
    this.timeout(300000);
    const svgFile = target("CAS_APP_PICK_SVG");
    const pngFile = target("CAS_APP_PICK_PNG");
    await openText(TEXT);
    await runAndWait();

    // The 2D plot in the view.
    await $('#results li.statement[data-line="1"] figure.graphic').click();
    await opened(1);
    expect(await $("#export-svg").isEnabled()).toBe(true);
    const svg = await exported("svg", svgFile);
    expect(svg.toString("utf8").startsWith("<svg")).toBe(true);
    expect(svg.toString("utf8")).toContain("scatterlayer");
    expect(svg.length).toBeGreaterThan(1000);

    const png = await exported("png", pngFile);
    isPng(png);
    const size: unknown = await browser.execute(
      'const f = document.querySelector("#graph .plot")._fullLayout; return [Math.round(f.width), Math.round(f.height)];',
    );
    expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual(size as [number, number]);
    await shootFile(svg, "image/svg+xml", "export-svg");
    await shootFile(png, "image/png", "export-png");

    // The 3D plot: no SVG, PNG still.
    await $("#graph-list").selectByAttribute("value", "2");
    await opened(2);
    const svgButton = await $("#export-svg");
    expect(await svgButton.isEnabled()).toBe(false);
    expect(await svgButton.getAttribute("title")).toBe("3D graphs export as PNG");
    const png3d = await exported("png", pngFile);
    isPng(png3d);
    // The whole scene inside the PNG (CAS-770): no pixel with a channel < 245 in the outer 2% columns.
    const edges: unknown = await browser.executeAsync(
      `const done = arguments[arguments.length - 1];
      const img = new Image();
      img.onload = () => {
        const canvas = document.createElement("canvas");
        canvas.width = img.naturalWidth;
        canvas.height = img.naturalHeight;
        const ctx = canvas.getContext("2d");
        ctx.drawImage(img, 0, 0);
        const px = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
        const band = Math.max(1, Math.floor(canvas.width * 0.02));
        const dark = (x0, x1) => {
          let n = 0;
          for (let y = 0; y < canvas.height; y++)
            for (let x = x0; x < x1; x++) {
              const k = 4 * (y * canvas.width + x);
              if (px[k] < 245 || px[k + 1] < 245 || px[k + 2] < 245) n++;
            }
          return n;
        };
        done({ left: dark(0, band), right: dark(canvas.width - band, canvas.width) });
      };
      img.onerror = () => done({ error: "png3d did not decode" });
      img.src = arguments[0];`,
      `data:image/png;base64,${png3d.toString("base64")}`,
    );
    console.log("png3d dark edge pixels:", edges);
    expect(edges).toEqual({ left: 0, right: 0 });
    await shoot("export");
    await shootFile(png3d, "image/png", "export-png-3d");
  });
});
