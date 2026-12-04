// Scenario 3, `open-save` (CAS-DOC-62 §7, §8): Open shows the fixture's four
// lines; after ` + 2` is typed at the end of line 3, Save writes the editor's
// text to the file (CAS_APP_PICK_PATH), read back here with fs. `#file` and the
// window title name the file and mark the unsaved edit (CAS-715).

import { readFileSync } from "node:fs";
import path from "node:path";
import { $, $$, browser, expect } from "@wdio/globals";
import { FIXTURE, WAIT, editorText, openFixture, shoot, type } from "../helpers";

/** Waits until `#file` and the page title name `name`, marked unsaved when `dirty`. */
async function named(name: string, dirty: boolean, when: string): Promise<void> {
  const file = await $("#file");
  const label = dirty ? `${name} •` : name;
  const title = `${dirty ? "• " : ""}${name} — cas`;
  await browser.waitUntil(
    async () =>
      (await file.getProperty("textContent")) === label &&
      (await file.getAttribute("data-dirty")) === (dirty ? "true" : null) &&
      (await browser.getTitle()) === title,
    { timeout: WAIT, timeoutMsg: `${when}: #file and the title never read ${label} / ${title}` },
  );
}

describe("open-save", () => {
  it("opens the fixture, edits line 3 and saves the editor's text", async () => {
    const target = await openFixture();
    expect(await $$(".cm-line").length).toBe(4);
    const name = path.basename(target);
    await named(name, false, "after Open");
    expect(await $("#file").getAttribute("title")).toBe(target);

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
    await named(name, true, "after the edit");
    await shoot("open-save-dirty");

    await browser.keys("Escape");
    await $("#save").click();
    await browser.waitUntil(async () => readFileSync(target, "utf8") === edited, {
      timeout: WAIT,
      timeoutMsg: "the saved file never equalled the editor's text",
    });
    expect(readFileSync(target, "utf8")).toBe(await editorText());
    await named(name, false, "after Save");

    await shoot("open-save");
  });
});
