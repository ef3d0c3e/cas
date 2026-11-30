// Scenario 11, `gallery` (CAS-DOC-62 §6, §8): the gallery document runs; every
// statement shows a `math` element, except the last (a polynomial whose MathML
// is over the server's 262144-byte cap), which shows the input-text fallback.
// The screenshot is the input of the per-construct verdict.

import { $$, browser, expect } from "@wdio/globals";
import { GALLERY, openText, runAndWait, twoFrames } from "../helpers";

describe("gallery", () => {
  it("renders each construct as MathML, the last as input text", async () => {
    await openText(GALLERY);
    await runAndWait();

    const lines = GALLERY.split("\n");
    const statements = await $$("#results li.statement").getElements();
    expect(statements.length).toBe(lines.length);
    for (let i = 0; i < statements.length; i++) {
      const item = statements[i]!;
      expect(await item.getAttribute("data-line")).toBe(String(i + 1));
      expect(await item.getAttribute("data-status")).toBe("ran");
      const math = await item.$$(".value .math math").length;
      const input = await item.$$(".value code.input").length;
      if (i < lines.length - 1) {
        expect([lines[i], math, input]).toEqual([lines[i], 1, 0]);
      } else {
        expect([lines[i], math, input]).toEqual([lines[i], 0, 1]);
      }
    }

    await twoFrames();
    await browser.saveScreenshot("e2e/out/gallery.png");
  });
});
