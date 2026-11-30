// Scenario 6, `signature` (CAS-DOC-62 §8): typing `f(` shows a signature
// tooltip naming `f`, and typing `1,` keeps it open (cas-lsp's triggers are `(`
// and `,`). Tooltip classes: lsp-client's `.cm-lsp-signature-tooltip` holding
// `.cm-lsp-signature`.

import { $$, browser } from "@wdio/globals";
import { WAIT, editorText, enter, openFixture, twoFrames, type } from "../helpers";

async function signatureShows(what: string): Promise<void> {
  await browser.waitUntil(
    async () => {
      for (const tip of await $$(".cm-lsp-signature-tooltip .cm-lsp-signature")) {
        if ((await tip.getText()).includes("f")) return true;
      }
      return false;
    },
    { timeout: WAIT, timeoutMsg: `no signature tooltip naming f ${what}` },
  );
}

describe("signature", () => {
  it("shows f's signature after f( and keeps it after 1,", async () => {
    await openFixture();
    await $$(".cm-line")[0]!.click();
    await browser.keys(["Control", "End"]);
    await enter();
    await type("f(");
    await signatureShows("after f(");

    await type("1,");
    await browser.waitUntil(async () => (await editorText()).endsWith("\nf(1,"), {
      timeout: WAIT,
      timeoutMsg: "line 5 never read f(1,",
    });
    await signatureShows("after 1,");

    await twoFrames();
    await browser.saveScreenshot("e2e/out/signature.png");
  });
});
