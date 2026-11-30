// Scenario 12, `stale` (CAS-DOC-62 §5, §8): after a run, an edit marks `#results`
// stale and shows its label; clicking line 3's statement does not move the cursor.

import { $, $$, browser, expect } from "@wdio/globals";
import { WAIT, cursorLine, openFixture, runAndWait, twoFrames } from "../helpers";

describe("stale", () => {
  it("marks the results stale after an edit and stops jumping", async () => {
    await openFixture();
    await runAndWait();
    const results = await $("#results");
    expect(await results.getAttribute("class")).not.toContain("stale");

    await $$(".cm-line")[0]!.click();
    await browser.keys("End");
    await browser.keys(" ");
    await browser.waitUntil(async () => ((await results.getAttribute("class")) ?? "").includes("stale"), {
      timeout: WAIT,
      timeoutMsg: "#results never got the stale class after an edit",
    });
    const label = await $("#results .stale-label");
    expect(await label.isDisplayed()).toBe(true);
    expect(await label.getText()).toBe("Edited since this run");
    expect(await cursorLine()).toBe(1);

    const line3 = await $('#results li.statement[data-line="3"]');
    expect(await line3.getAttribute("title")).toBe("the text has changed since this run");
    await line3.click();
    await twoFrames();
    expect(await cursorLine()).toBe(1);

    await browser.saveScreenshot("e2e/out/stale.png");
  });
});
