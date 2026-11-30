// Shared by the e2e scenarios (CAS-DOC-62 §8): the fixture, the editor's text,
// key and token helpers, the two-frame wait before a screenshot, and Open of the
// fixture through CAS_APP_PICK_PATH (§7).

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { $, $$, browser } from "@wdio/globals";

export const WAIT = 20000;

const here = path.dirname(fileURLToPath(import.meta.url));
// Without its final newline the missing-operand error sits on line 4 (C0143).
export const FIXTURE = readFileSync(path.resolve(here, "../../editors/nvim/fixture.cas"), "utf8").replace(/\n$/, "");

export async function editorText(): Promise<string> {
  const texts = await $$(".cm-line").map((line) => line.getText());
  return texts.join("\n");
}

// browser.keys presses every key it is given down, then releases them all (a chord),
// so text is typed one key per call and Escape then Enter are two calls.
export async function enter(): Promise<void> {
  await browser.keys("Escape");
  await browser.keys("Enter");
}

/** Types `text` one key per call (C0151). */
export async function type(text: string): Promise<void> {
  for (const char of text) await browser.keys(char);
}

/** The first span with `className` on line `n` (1-based) whose text is one of `texts`. */
export async function token(n: number, className: string, texts: string[]): Promise<WebdriverIO.Element | undefined> {
  const line = (await $$(".cm-line"))[n - 1];
  if (line == null) return undefined;
  for (const span of await line.$$(`span.${className}`)) {
    if (texts.includes(await span.getText())) return span;
  }
  return undefined;
}

/** Two animation frames, so a screenshot shows the state just asserted (C0149). */
export async function twoFrames(): Promise<void> {
  // The callback runs in the page; e2e/ has no DOM lib, so the frame call is typed here.
  await browser.executeAsync((done: () => void) => {
    const w = globalThis as unknown as { requestAnimationFrame(cb: () => void): number };
    w.requestAnimationFrame(() => w.requestAnimationFrame(() => done()));
  });
}

/**
 * Writes FIXTURE to CAS_APP_PICK_PATH (the job sets it, §7), waits for the
 * version check, clicks `#open` and waits for the editor to show it. Returns the path.
 */
export async function openFixture(): Promise<string> {
  const target = process.env.CAS_APP_PICK_PATH;
  if (target == null || target === "") throw new Error("CAS_APP_PICK_PATH is not set");
  mkdirSync(path.dirname(target), { recursive: true });
  writeFileSync(target, FIXTURE);
  const status = await $("#status");
  await browser.waitUntil(async () => (await status.getAttribute("data-cas-version")) === "1", {
    timeout: WAIT,
    timeoutMsg: "#status never got data-cas-version=1",
  });
  await $("#open").click();
  await browser.waitUntil(async () => (await editorText()) === FIXTURE, {
    timeout: WAIT,
    timeoutMsg: "Open never showed the fixture",
  });
  return target;
}
