// Scenario 13, `symbols` (CAS-DOC-62 §4 Symbols view, §5, §8): after a run,
// `#symbols` lists f (rule) then y (value) in the server's order; clicking a row
// moves the cursor to its line; an edit marks the view stale and shows its label.

import { $, $$, browser, expect } from "@wdio/globals";
import { WAIT, cursorLine, openFixture, runAndWait, twoFrames } from "../helpers";

// WebKitWebDriver refuses a click on a `tr` (element not interactable, CI 46450797500):
// click the row's name cell, scrolled into view; the click bubbles to the row's listener.
async function clickRow(name: string): Promise<void> {
  const cell = await $(`#symbols tr[data-name="${name}"] td`);
  await cell.scrollIntoView();
  await cell.click();
}

describe("symbols", () => {
  it("lists the definitions, jumps to them and goes stale after an edit", async () => {
    await openFixture();
    await runAndWait();
    await browser.waitUntil(async () => (await $$("#symbols tr[data-name]").length) > 0, {
      timeout: WAIT,
      timeoutMsg: "#symbols never showed a definition",
    });
    const rows = await $$("#symbols tr[data-name]");
    const shown: string[][] = [];
    for (const row of rows) {
      const cells = await row.$$("td").map((cell) => cell.getText());
      shown.push([(await row.getAttribute("data-name")) ?? "", (await row.getAttribute("data-kind")) ?? "", ...cells]);
    }
    expect(shown).toEqual([
      ["f", "rule", "f", "rule", "f(x) := x^2 + 1"],
      ["y", "value", "y", "value", "10"],
    ]);
    const symbols = await $("#symbols");
    expect(await symbols.getAttribute("class")).not.toContain("stale");

    await clickRow("y");
    await twoFrames();
    expect(await cursorLine()).toBe(2);
    await clickRow("f");
    await twoFrames();
    expect(await cursorLine()).toBe(1);

    await $$(".cm-line")[0]!.click();
    await browser.keys("End");
    await browser.keys(" ");
    await browser.waitUntil(async () => ((await symbols.getAttribute("class")) ?? "").includes("stale"), {
      timeout: WAIT,
      timeoutMsg: "#symbols never got the stale class after an edit",
    });
    const label = await $("#symbols .stale-label");
    expect(await label.isDisplayed()).toBe(true);
    expect(await label.getText()).toBe("Edited since this run");

    await browser.saveScreenshot("e2e/out/symbols.png");
  });
});
