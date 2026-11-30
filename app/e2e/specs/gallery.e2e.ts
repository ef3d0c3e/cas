// Scenario 11, `gallery` (CAS-DOC-62 §6, §8): the gallery document runs; every
// statement shows a `math` element, except the KaTeX ones (results.ts
// FALLBACK_KINDS: the subscript, the matrix and the parentheses lines) and the
// last (a polynomial whose MathML is over the server's 262144-byte cap), which
// shows the input-text fallback.
// The screenshot is the input of the per-construct verdict.

import { $$, browser, expect } from "@wdio/globals";
import { GALLERY, openText, runAndWait, twoFrames } from "../helpers";

// The lines results.ts renders through KaTeX (mfenced, or a script's bare-text mrow).
// mfenced (matrix brackets, parentheses, hold's call parentheses) or a bare-text
// script mrow: the lines CI run 46429097910 showed KaTeX for (T6 verdict, CAS-DOC-62 §6).
const KATEX = new Set([
  "x_1^2 + y^n",
  "[[1, 2], [3, 4]]",
  "hold(sum(1/n^2, n, 1, 17))",
  "hold(int(exp(-x^2), x, 0, 1))",
  "(x + 1)^2*(y - 1)",
]);

describe("gallery", () => {
  it("renders each construct as MathML or KaTeX, the last as input text", async () => {
    await openText(GALLERY);
    await runAndWait();

    const lines = GALLERY.split("\n");
    const statements = await $$("#results li.statement").getElements();
    expect(statements.length).toBe(lines.length);
    for (let i = 0; i < statements.length; i++) {
      const item = statements[i]!;
      expect(await item.getAttribute("data-line")).toBe(String(i + 1));
      expect(await item.getAttribute("data-status")).toBe("ran");
      const katex = await item.$$(".value .math .katex").length;
      // KaTeX writes its own `math` inside `.katex-mathml`; a direct child is ours.
      const math = await item.$$(".value .math > math").length;
      const input = await item.$$(".value code.input").length;
      if (i === lines.length - 1) {
        expect([lines[i], katex, math, input]).toEqual([lines[i], 0, 0, 1]);
      } else if (KATEX.has(lines[i]!)) {
        expect([lines[i], katex, math, input]).toEqual([lines[i], 1, 0, 0]);
      } else {
        expect([lines[i], katex, math, input]).toEqual([lines[i], 0, 1, 0]);
      }
    }

    await twoFrames();
    await browser.saveScreenshot("e2e/out/gallery.png");
  });
});
