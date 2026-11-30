// Scenario 8, `colouring` (CAS-DOC-62 §8, §11): on line 1, `f` carries
// cas-tok-function and `2` cas-tok-number, and their computed colours differ.

import { browser, expect } from "@wdio/globals";
import { WAIT, openFixture, token, twoFrames } from "../helpers";

describe("colouring", () => {
  it("colours line 1's function and number differently", async () => {
    await openFixture();
    let fn: WebdriverIO.Element | undefined;
    let num: WebdriverIO.Element | undefined;
    await browser.waitUntil(
      async () => {
        fn = await token(1, "cas-tok-function", ["f"]);
        num = await token(1, "cas-tok-number", ["2"]);
        return fn != null && num != null;
      },
      { timeout: WAIT, timeoutMsg: "line 1 never got cas-tok-function `f` and cas-tok-number `2`" },
    );
    const fnColour = (await fn!.getCSSProperty("color")).value;
    const numColour = (await num!.getCSSProperty("color")).value;
    expect(fnColour).not.toBe(numColour);

    await twoFrames();
    await browser.saveScreenshot("e2e/out/colouring.png");
  });
});
