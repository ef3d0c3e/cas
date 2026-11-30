// Scenario 3, `open-save` (CAS-DOC-62 §7, §8): Open shows the fixture's four
// lines; after ` + 2` is typed at the end of line 3, Save writes the editor's
// text to the file (CAS_APP_PICK_PATH), read back here with fs.

import { readFileSync } from "node:fs";
import { $, $$, browser, expect } from "@wdio/globals";
import { FIXTURE, WAIT, editorText, openFixture, twoFrames, type } from "../helpers";

describe("open-save", () => {
  it("opens the fixture, edits line 3 and saves the editor's text", async () => {
    const target = await openFixture();
    expect(await $$(".cm-line").length).toBe(4);

    await $$(".cm-line")[2]!.click();
    await browser.keys("End");
    await type(" + 2");
    const lines = FIXTURE.split("\n");
    lines[2] += " + 2";
    const edited = lines.join("\n");
    await browser.waitUntil(async () => (await editorText()) === edited, {
      timeout: WAIT,
      timeoutMsg: "line 3 never read `f(y) - 1 + 2`",
    });

    await browser.keys("Escape");
    await $("#save").click();
    await browser.waitUntil(async () => readFileSync(target, "utf8") === edited, {
      timeout: WAIT,
      timeoutMsg: "the saved file never equalled the editor's text",
    });
    expect(readFileSync(target, "utf8")).toBe(await editorText());

    await twoFrames();
    await browser.saveScreenshot("e2e/out/open-save.png");
  });
});
