// Scenario 9, `run` (CAS-DOC-62 §4, §8): Run on the fixture; line 3's statement
// ran and shows the math `100` at its value's left edge; line 4 carries one
// error message, and clicking it puts the cursor on line 4.

import { $, $$, browser, expect } from "@wdio/globals";
import { WAIT, cursorLine, mathBoxes, openFixture, runAndWait, shoot } from "../helpers";

describe("run", () => {
  it("shows the fixture's results and jumps to line 4's error", async () => {
    await openFixture();
    await runAndWait();

    const line3 = await $('#results li.statement[data-line="3"]');
    expect(await line3.getAttribute("data-status")).toBe("ran");
    await browser.waitUntil(async () => (await line3.$(".math math").getProperty("textContent")) === "100", {
      timeout: WAIT,
      timeoutMsg: "line 3 never showed the math 100",
    });
    // Left-aligned (CAS-712): line 3's math within 4 px of its `.value`'s left.
    const box = (await mathBoxes()).find((b) => b.line === 3);
    expect(box?.left).not.toBeNull();
    expect(Math.abs(box!.left! - box!.valueLeft)).toBeLessThanOrEqual(4);

    // The server may answer more than one statement on line 4 (`z := 1 +`); one error among them.
    const errors = await $$('#results li.statement[data-line="4"] .message[data-severity="1"]').getElements();
    expect(errors.length).toBe(1);
    await errors[0]!.click();
    await browser.waitUntil(async () => (await cursorLine()) === 4, {
      timeout: WAIT,
      timeoutMsg: "clicking line 4's error never put the cursor on line 4",
    });

    await shoot("run");
  });
});
