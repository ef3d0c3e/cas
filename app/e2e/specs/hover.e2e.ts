// Scenario 5, `hover` (CAS-DOC-62 §8): hovering `sin` in a typed `sin(x)` shows
// its documentation (non-empty, contains `sin`); hovering line 3's call of `f`
// shows a tooltip containing `f(x)`. Tooltip classes: @codemirror/view's
// `.cm-tooltip-hover` holding lsp-client's `.cm-lsp-hover-tooltip`.

import { $, $$, browser } from "@wdio/globals";
import { WAIT, editorText, enter, openFixture, token, twoFrames, type } from "../helpers";

/** Hovers `span` and waits for a hover tooltip whose text satisfies `ok`. */
async function hoverShows(span: WebdriverIO.Element, ok: (text: string) => boolean, what: string): Promise<void> {
  await span.moveTo();
  await browser.waitUntil(
    async () => {
      for (const tip of await $$(".cm-tooltip-hover .cm-lsp-hover-tooltip")) {
        if (ok(await tip.getText())) return true;
      }
      return false;
    },
    { timeout: WAIT, timeoutMsg: `no hover tooltip ${what}` },
  );
}

/** Waits for line `n`'s span `text` with `className`. */
async function waitToken(n: number, className: string, text: string): Promise<WebdriverIO.Element> {
  let found: WebdriverIO.Element | undefined;
  await browser.waitUntil(
    async () => {
      found = await token(n, className, [text]);
      return found != null;
    },
    { timeout: WAIT, timeoutMsg: `line ${n} never got ${className} \`${text}\`` },
  );
  return found!;
}

describe("hover", () => {
  it("shows sin's documentation and f's definition", async () => {
    await openFixture();
    await $$(".cm-line")[0]!.click();
    await browser.keys(["Control", "End"]);
    await enter();
    await type("sin(x)");
    await browser.keys("Escape");
    await browser.waitUntil(async () => (await editorText()).endsWith("\nsin(x)"), {
      timeout: WAIT,
      timeoutMsg: "line 5 never read sin(x)",
    });

    // cas-lsp marks builtins as functions (semantic_tokens.rs:148).
    const sin = await waitToken(5, "cas-tok-function", "sin");
    await hoverShows(sin, (text) => text.trim() !== "" && text.includes("sin"), "for sin containing `sin`");
    await $("#status").moveTo();
    await browser.waitUntil(async () => (await $$(".cm-tooltip-hover").length) === 0, {
      timeout: WAIT,
      timeoutMsg: "the sin tooltip never closed",
    });

    const call = await waitToken(3, "cas-tok-function", "f");
    await hoverShows(call, (text) => text.includes("f(x)"), "for f containing f(x)");

    await twoFrames();
    await browser.saveScreenshot("e2e/out/hover.png");
  });
});
