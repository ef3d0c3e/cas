// Scenario 7, `diagnostics` (CAS-DOC-62 §8): the fixture has exactly one error
// mark, on line 4, and hovering its gutter marker shows a non-empty message.
// Classes from @codemirror/lint: `.cm-lintRange-error` / `.cm-lintPoint-error`
// in the text, `.cm-lint-marker-error` in the gutter, `.cm-tooltip-lint
// .cm-diagnosticText` for the message. The colouring may split one mark into
// several spans, so "one mark" is one gutter marker with line 4 the only line
// holding error spans.

import { $, $$, browser, expect } from "@wdio/globals";
import { WAIT, openFixture, twoFrames } from "../helpers";

/** The 1-based lines that hold an error mark. */
async function errorLines(): Promise<number[]> {
  const counts = await $$(".cm-line").map((line) => line.$$(".cm-lintRange-error, .cm-lintPoint-error").length);
  const lines: number[] = [];
  counts.forEach((count, i) => {
    if (count > 0) lines.push(i + 1);
  });
  return lines;
}

describe("diagnostics", () => {
  it("marks line 4 once and shows its message", async () => {
    await openFixture();
    await browser.waitUntil(
      async () => (await $$(".cm-lint-marker-error").length) === 1 && (await errorLines()).join(",") === "4",
      { timeout: WAIT, timeoutMsg: "the error marks were not exactly one, on line 4" },
    );

    await $(".cm-lint-marker-error").moveTo();
    let message = "";
    await browser.waitUntil(
      async () => {
        const text = $(".cm-tooltip-lint .cm-diagnosticText");
        if (!(await text.isExisting())) return false;
        message = (await text.getText()).trim();
        return message !== "";
      },
      { timeout: WAIT, timeoutMsg: "hovering the error marker never showed a message" },
    );
    expect(message).not.toBe("");

    await twoFrames();
    await browser.saveScreenshot("e2e/out/diagnostics.png");
  });
});
