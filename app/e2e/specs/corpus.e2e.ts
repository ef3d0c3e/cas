// Scenario 20, `corpus` (CAS-768): every file of examples/expected.txt, in its
// order, in one app session. Each is opened (without its final newline) and run;
// the wait is for a pane neither busy nor stale with statements (the previous
// file's rows go stale on Open, so they never satisfy it). Asserts no
// `.run-error`, #server-exited hidden, #status data-cas-version "1", and each
// row's data-status against the manifest (`<line0>:<status>`, unlisted = "ran"),
// every listed line having a row. Once no figure.graphic is pending:
// shot corpus-<file without .cas>.png per file (CAS-761).

import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { $, $$, browser, expect } from "@wdio/globals";
import { openText, shoot } from "../helpers";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "../../..");
/** A run of the longest file on CI's runner. */
const RUN_WAIT = 120000;
/** Plotly's import and the inline figures, on a software GL. */
const DRAW_WAIT = 240000;

type Entry = { file: string; source: string; statuses: Map<number, string> };

/** examples/expected.txt: `<file> <source> [<line0>:<status>...]` per line. */
const MANIFEST: Entry[] = readFileSync(path.join(root, "examples/expected.txt"), "utf8")
  .split("\n")
  .filter((line) => line.trim() !== "")
  .map((line) => {
    const [file, source, ...rest] = line.trim().split(/\s+/);
    const statuses = new Map<number, string>();
    for (const pair of rest) {
      const [at, status] = pair.split(":");
      statuses.set(Number(at), status!);
    }
    return { file: file!, source: source!, statuses };
  });

/** Each `#results li.statement`'s `[data-line, data-status]`. */
async function rows(): Promise<[number, string][]> {
  const got: unknown = await browser.execute(
    `return [...document.querySelectorAll("#results li.statement")].map((li) => [Number(li.getAttribute("data-line")), li.getAttribute("data-status")]);`,
  );
  return got as [number, string][];
}

describe("corpus", () => {
  for (const { file, source, statuses } of MANIFEST) {
    it(`runs ${file} as the manifest says`, async function () {
      this.timeout(RUN_WAIT + DRAW_WAIT + 60000);
      await openText(readFileSync(path.join(root, source), "utf8").replace(/\n$/, ""));
      await $("#run").click();
      const results = await $("#results");
      await browser.waitUntil(
        async () =>
          (await results.getAttribute("aria-busy")) !== "true" &&
          !((await results.getAttribute("class")) ?? "").split(/\s+/).includes("stale") &&
          (await $$("#results li.statement").length) > 0,
        { timeout: RUN_WAIT, timeoutMsg: `${file}: the run never answered` },
      );
      const runError: unknown = await browser.execute(
        `return [...document.querySelectorAll(".run-error")].map((e) => e.textContent).join(" | ");`,
      );
      expect(`${file}: ${runError as string}`).toBe(`${file}: `);
      const exitedHidden: unknown = await browser.execute(
        `return document.querySelector("#server-exited")?.hidden ?? true;`,
      );
      expect(exitedHidden).toBe(true);
      expect(await $("#status").getAttribute("data-cas-version")).toBe("1");

      const got = await rows();
      const mismatches: string[] = [];
      for (const [line, status] of got) {
        const want = statuses.get(line - 1) ?? "ran";
        if (status !== want) mismatches.push(`line0 ${line - 1}: ${status}, want ${want}`);
      }
      for (const line0 of statuses.keys()) {
        if (!got.some(([line]) => line - 1 === line0)) mismatches.push(`line0 ${line0}: no row`);
      }
      if (mismatches.length > 0) throw new Error(`${file}: ${mismatches.join("; ")}`);

      let pending = -1;
      await browser
        .waitUntil(
          async () => {
            const n: unknown = await browser.execute(
              `return [...document.querySelectorAll("figure.graphic")].filter((f) => f.getAttribute("data-state") === "pending").length;`,
            );
            pending = n as number;
            return pending === 0;
          },
          { timeout: DRAW_WAIT, interval: 500 },
        )
        .catch(() => {
          throw new Error(`${file}: ${pending} figures still pending`);
        });
      await shoot(`corpus-${path.basename(file, ".cas")}`);
    });
  }
});
