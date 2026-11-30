// Scenario 1, `shell` (CAS-DOC-62 §8): the page started cas-lsp, initialize
// came back through the Channel, and the cas methods version check passed.
// That proves the IPC both ways.

import { $, browser, expect } from "@wdio/globals";

const WAIT = 20000;

describe("shell", () => {
  it("shows cas-lsp's version once the version check passes", async () => {
    const status = await $("#status");
    await browser.waitUntil(async () => (await status.getAttribute("data-cas-version")) != null, {
      timeout: WAIT,
      timeoutMsg: "#status never got data-cas-version (initialize did not answer)",
    });
    await expect(status).toHaveAttribute("data-cas-version", "1");
    expect(await status.getText()).toMatch(/^cas-lsp \d+\.\d+\.\d+$/);
    await browser.saveScreenshot("e2e/out/shell.png");
  });
});
