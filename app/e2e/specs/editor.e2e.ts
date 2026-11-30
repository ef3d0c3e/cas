// Scenario 2, `editor` (CAS-DOC-62 §8, §11): the fixture typed into CodeMirror
// through WebDriver keys gets cas-lsp's error mark on line 4, semantic colouring,
// a hover, `sin` offered, and a cas/run answer through the editor's client.

import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { $, $$, browser, expect } from "@wdio/globals";

const WAIT = 20000;

const here = path.dirname(fileURLToPath(import.meta.url));
// Without its final newline the missing-operand error sits on line 4 (C0143).
const FIXTURE = readFileSync(path.resolve(here, "../../../editors/nvim/fixture.cas"), "utf8").replace(/\n$/, "");

async function editorText(): Promise<string> {
  const texts = await $$(".cm-line").map((line) => line.getText());
  return texts.join("\n");
}

// browser.keys presses every key it is given down, then releases them all (a chord),
// so text is typed one key per call and Escape then Enter are two calls.
async function enter(): Promise<void> {
  await browser.keys("Escape");
  await browser.keys("Enter");
}

/** The first span with `className` on line `n` (1-based) whose text is one of `texts`. */
async function token(n: number, className: string, texts: string[]): Promise<WebdriverIO.Element | undefined> {
  const line = (await $$(".cm-line"))[n - 1];
  if (line == null) return undefined;
  for (const span of await line.$$(`span.${className}`)) {
    if (texts.includes(await span.getText())) return span;
  }
  return undefined;
}

describe("editor", () => {
  it("shows the server's marks, colours, hover, completion and run answer", async () => {
    const status = await $("#status");
    await browser.waitUntil(async () => (await status.getAttribute("data-cas-version")) === "1", {
      timeout: WAIT,
      timeoutMsg: "#status never got data-cas-version=1",
    });

    await $(".cm-content").click();
    const lines = FIXTURE.split("\n");
    for (const [i, line] of lines.entries()) {
      for (const char of line) await browser.keys(char);
      // An open completion list would take Enter.
      if (i < lines.length - 1) await enter();
    }
    await browser.waitUntil(async () => (await editorText()) === FIXTURE, {
      timeout: WAIT,
      timeoutMsg: "the editor's text never equalled the fixture",
    });

    // (a) the error mark on line 4, in the text and in the gutter.
    await browser.waitUntil(
      async () => {
        const line4 = (await $$(".cm-line"))[3];
        if (line4 == null) return false;
        return (await line4.$$(".cm-lintRange-error, .cm-lintPoint-error").length) > 0;
      },
      { timeout: WAIT, timeoutMsg: "no error mark on line 4" },
    );
    await browser.waitUntil(async () => (await $$(".cm-lint-marker-error").length) > 0, {
      timeout: WAIT,
      timeoutMsg: "no error marker in the lint gutter",
    });

    // (b) colouring on line 1: `f` is a function, `2` (or `1`) a number, in different colours.
    let fn: WebdriverIO.Element | undefined;
    let num: WebdriverIO.Element | undefined;
    await browser.waitUntil(
      async () => {
        fn = await token(1, "cas-tok-function", ["f"]);
        num = await token(1, "cas-tok-number", ["2", "1"]);
        return fn != null && num != null;
      },
      { timeout: WAIT, timeoutMsg: "line 1 never got cas-tok-function `f` and cas-tok-number `2`" },
    );
    const fnColour = (await fn!.getCSSProperty("color")).value;
    const numColour = (await num!.getCSSProperty("color")).value;
    expect(fnColour).not.toBe(numColour);

    // (c) hover on line 3's call of `f`.
    let call: WebdriverIO.Element | undefined;
    await browser.waitUntil(
      async () => {
        call = await token(3, "cas-tok-function", ["f"]);
        return call != null;
      },
      { timeout: WAIT, timeoutMsg: "line 3 never got cas-tok-function `f`" },
    );
    await call!.moveTo();
    await browser.waitUntil(
      async () => {
        const tips = await $$(".cm-tooltip-hover");
        for (const tip of tips) if ((await tip.getText()).includes("f(x)")) return true;
        return false;
      },
      { timeout: WAIT, timeoutMsg: "no hover tooltip containing f(x)" },
    );
    await $("#status").moveTo();

    // (d) completion on a new last line, then the line removed again.
    await browser.keys(["Control", "End"]);
    await enter();
    await browser.keys("s");
    await browser.keys("i");
    await browser.waitUntil(
      async () => {
        const labels = await $$(".cm-tooltip-autocomplete .cm-completionLabel").map((label) => label.getText());
        return labels.includes("sin");
      },
      { timeout: WAIT, timeoutMsg: "completion never offered sin" },
    );
    await browser.keys("Escape");
    for (let i = 0; i < 3; i++) await browser.keys("Backspace");
    await browser.waitUntil(async () => (await editorText()) === FIXTURE, {
      timeout: WAIT,
      timeoutMsg: "the editor's text did not return to the fixture",
    });

    // (e) cas/run through the editor's client: line 3 is f(10) - 1.
    await $("#run").click();
    await browser.waitUntil(
      async () => {
        const item = await $('#results li.statement[data-line="3"]');
        return (await item.isExisting()) && (await item.getText()).includes("100");
      },
      { timeout: WAIT, timeoutMsg: "#results never showed 100 for line 3" },
    );

    // Two animation frames so the shot shows the state just asserted (C0149).
    await browser.executeAsync((done: () => void) => {
      const w = globalThis as unknown as { requestAnimationFrame(cb: () => void): number };
      w.requestAnimationFrame(() => w.requestAnimationFrame(() => done()));
    });
    await browser.saveScreenshot("e2e/out/editor.png");
  });
});
