// Scenario 4, `completion` (CAS-DOC-62 §8): typing `si` on a new line offers
// `sin` in the completion list.

import { $$, browser } from "@wdio/globals";
import { WAIT, enter, openFixture, twoFrames, type } from "../helpers";

describe("completion", () => {
  it("offers sin for si", async () => {
    await openFixture();
    await $$(".cm-line")[0]!.click();
    await browser.keys(["Control", "End"]);
    await enter();
    await type("si");
    await browser.waitUntil(
      async () => {
        const labels = await $$(".cm-tooltip-autocomplete .cm-completionLabel").map((label) => label.getText());
        return labels.includes("sin");
      },
      { timeout: WAIT, timeoutMsg: "completion never offered sin" },
    );

    await twoFrames();
    await browser.saveScreenshot("e2e/out/completion.png");
  });
});
