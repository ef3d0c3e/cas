// Scenario 10, `stop` (CAS-DOC-62 §4, §8): the spin statement runs until Stop;
// its status is interrupted or notRun (C0141); then `1 + 1` runs and shows `2`,
// so the worker is free.

import { $, $$, browser, expect } from "@wdio/globals";
import { WAIT, editorText, openText, runAndWait, twoFrames, type } from "../helpers";

const SPIN = "begin k := 0; while true do k := k + 1 end; k end";

describe("stop", () => {
  it("interrupts a spinning run and runs again", async () => {
    await openText(SPIN);
    const results = await $("#results");
    const stop = await $("#stop");
    expect(await stop.isEnabled()).toBe(false);

    await $("#run").click();
    await browser.waitUntil(async () => (await results.getAttribute("aria-busy")) === "true", {
      timeout: WAIT,
      timeoutMsg: "#results never became busy",
    });
    expect(await $("#status").getText()).toBe("Running…");
    expect(await $("#run").isEnabled()).toBe(false);
    expect(await stop.isEnabled()).toBe(true);
    await stop.click();

    await browser.waitUntil(async () => (await results.getAttribute("aria-busy")) !== "true", {
      timeout: WAIT,
      timeoutMsg: "the run never answered after Stop",
    });
    const statements = await $$("#results li.statement").getElements();
    expect(statements.length).toBe(1);
    expect(["interrupted", "notRun"]).toContain(await statements[0]!.getAttribute("data-status"));
    expect(await stop.isEnabled()).toBe(false);

    // Replace the text with `1 + 1`, one key per call (C0151).
    await $(".cm-content").click();
    await browser.keys(["Control", "a"]);
    await type("1 + 1");
    await browser.waitUntil(async () => (await editorText()) === "1 + 1", {
      timeout: WAIT,
      timeoutMsg: "the editor's text never became `1 + 1`",
    });
    await browser.keys("Escape");
    await runAndWait();
    await browser.waitUntil(
      async () => (await $('#results li.statement[data-line="1"] .value').getProperty("textContent")) === "2",
      { timeout: WAIT, timeoutMsg: "`1 + 1` never showed 2" },
    );
    expect(await $('#results li.statement[data-line="1"]').getAttribute("data-status")).toBe("ran");

    await twoFrames();
    await browser.saveScreenshot("e2e/out/stop.png");
  });
});
