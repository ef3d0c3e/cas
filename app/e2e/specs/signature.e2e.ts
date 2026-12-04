// Scenario 6, `signature` (CAS-DOC-62 §8, §19 CAS-716): typing `f(` shows a
// signature tooltip naming `f` below the typed line with `x` marked
// (`span.cas-sig-active`); after a two-parameter rule `h(a, b) := a*b`, typing
// `h(1, ` marks `b`. cas-lsp's triggers are `(` and `,`. Tooltip classes:
// `.cm-lsp-signature-tooltip` holding `.cm-lsp-signature` (signature.ts).

import { $$, browser, expect } from "@wdio/globals";
import { WAIT, editorText, enter, openFixture, shoot, type } from "../helpers";

/** Waits until the tooltip names `name` and marks `param`. */
async function signatureMarks(name: string, param: string, what: string): Promise<void> {
  await browser.waitUntil(
    async () => {
      for (const tip of await $$(".cm-lsp-signature-tooltip .cm-lsp-signature")) {
        if (!(await tip.getText()).includes(name)) continue;
        const active = await tip.$(".cas-sig-active");
        if ((await active.isExisting()) && (await active.getText()) === param) return true;
      }
      return false;
    },
    { timeout: WAIT, timeoutMsg: `no signature tooltip naming ${name} with ${param} marked ${what}` },
  );
}

/** Waits until the editor's text ends with `tail`. */
async function textEnds(tail: string): Promise<void> {
  await browser.waitUntil(async () => (await editorText()).trimEnd().endsWith(tail), {
    timeout: WAIT,
    timeoutMsg: `the text never ended with ${JSON.stringify(tail)}`,
  });
}

/** The tooltip's top and the bottom of `.cm-line` n (1-based), measured in the page (e2e has no DOM lib). */
async function tooltipAndLine(n: number): Promise<{ top: number; bottom: number }> {
  const box: unknown = await browser.execute(`
    const tip = document.querySelector(".cm-tooltip.cm-lsp-signature-tooltip");
    const line = document.querySelectorAll(".cm-line")[${n - 1}];
    if (tip == null || line == null) return null;
    return { top: tip.getBoundingClientRect().top, bottom: line.getBoundingClientRect().bottom };
  `);
  if (box == null) throw new Error(`no signature tooltip or no line ${n}`);
  return box as { top: number; bottom: number };
}

describe("signature", () => {
  it("shows f's signature below the line with x marked, then marks h's second parameter", async () => {
    await openFixture();
    await $$(".cm-line")[0]!.click();
    await browser.keys(["Control", "End"]);
    await enter();
    await type("f(");
    await textEnds("\nf(");
    await signatureMarks("f", "x", "after f(");
    // Below the typed line (line 5), so the line above stays readable.
    const { top, bottom } = await tooltipAndLine(5);
    expect(top).toBeGreaterThanOrEqual(bottom - 1);

    await type("1)");
    await enter();
    await type("h(a, b) := a*b");
    await enter();
    await type("h(1, ");
    // getText may drop the line's trailing space.
    await textEnds("\nf(1)\nh(a, b) := a*b\nh(1,");
    await signatureMarks("h", "b", "after h(1, ");

    await shoot("signature");
  });
});
