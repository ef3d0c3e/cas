// Shared by the e2e scenarios (CAS-DOC-62 §8): the fixture and the gallery, the
// editor's text, key and token helpers, the screenshot (fresh tokens, two frames),
// Open of a text through CAS_APP_PICK_PATH (§7), the cursor's line and a run.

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
 * The screenshot `e2e/out/<name>.png`, once the colouring is on screen: waits for
 * `.cm-content[data-cas-tokens="fresh"]` (semantic.ts), asserts a `cas-tok-` span
 * when the editor has text (shell's editor is empty), then two frames.
 */
export async function shoot(name: string): Promise<void> {
  // Queried each time: shell's shot may come before the editor exists.
  await browser.waitUntil(async () => (await $(".cm-content").getAttribute("data-cas-tokens")) === "fresh", {
    timeout: WAIT,
    timeoutMsg: `${name}: the editor's tokens never became fresh`,
  });
  if ((await editorText()) !== "" && (await $$('.cm-content span[class*="cas-tok-"]').length) === 0) {
    throw new Error(`${name}: fresh tokens but no cas-tok- span in the editor`);
  }
  await twoFrames();
  await browser.saveScreenshot(`e2e/out/${name}.png`);
}

/** A `.value .math` as drawn: its first drawn box's left against `.value`'s, its widths, its height. */
export interface MathBox {
  line: number;
  wrapped: boolean;
  /** The `math` (MathML) or the first `.katex-html .base` (KaTeX); null when neither is there. */
  left: number | null;
  valueLeft: number;
  scrollWidth: number;
  clientWidth: number;
  height: number;
  /** `.value`'s text line height (1.2 font sizes for `normal`). */
  lineHeight: number;
}

/** One MathBox per `#results li.statement` that shows a `.math`, in order. */
export async function mathBoxes(): Promise<MathBox[]> {
  // Measured in the page; a string script: e2e's tsconfig has no DOM lib.
  const boxes: unknown = await browser.execute(`
    const boxes = [];
    for (const item of document.querySelectorAll("#results li.statement")) {
      const value = item.querySelector(".value");
      const math = item.querySelector(".value .math");
      if (value == null || math == null) continue;
      const drawn = math.querySelector(":scope > math") ?? math.querySelector(".katex-html .katex-base");
      const style = getComputedStyle(value);
      const size = parseFloat(style.fontSize);
      boxes.push({
        line: Number(item.getAttribute("data-line")),
        wrapped: math.classList.contains("wrapped"),
        left: drawn == null ? null : drawn.getBoundingClientRect().left,
        valueLeft: value.getBoundingClientRect().left,
        scrollWidth: math.scrollWidth,
        clientWidth: math.clientWidth,
        height: math.getBoundingClientRect().height,
        lineHeight: style.lineHeight === "normal" ? 1.2 * size : parseFloat(style.lineHeight),
      });
    }
    return boxes;
  `);
  return boxes as MathBox[];
}

/** The gallery document (§6), without its final newline. */
export const GALLERY = readFileSync(path.resolve(here, "gallery.cas"), "utf8").replace(/\n$/, "");

/**
 * Writes FIXTURE to CAS_APP_PICK_PATH (the job sets it, §7), waits for the
 * version check, clicks `#open` and waits for the editor to show it. Returns the path.
 */
export async function openFixture(): Promise<string> {
  return openText(FIXTURE);
}

/** As openFixture, for any `text`. */
export async function openText(text: string): Promise<string> {
  const target = process.env.CAS_APP_PICK_PATH;
  if (target == null || target === "") throw new Error("CAS_APP_PICK_PATH is not set");
  mkdirSync(path.dirname(target), { recursive: true });
  writeFileSync(target, text);
  const status = await $("#status");
  await browser.waitUntil(async () => (await status.getAttribute("data-cas-version")) === "1", {
    timeout: WAIT,
    timeoutMsg: "#status never got data-cas-version=1",
  });
  await $("#open").click();
  await browser.waitUntil(async () => (await editorText()) === text, {
    timeout: WAIT,
    timeoutMsg: "Open never showed the text",
  });
  return target;
}

/** The line (1-based) holding the primary cursor, by its drawn position; 0 when none holds it. */
export async function cursorLine(): Promise<number> {
  // The cursor layer is drawn only while the editor has focus: focus its content
  // (CodeMirror keeps its selection on focus) and let it draw first.
  await browser.execute(`document.querySelector(".cm-content")?.focus();`);
  await twoFrames();
  // Measured in the page: the cursor is a zero-width div, which WebKitWebDriver
  // refuses to measure ("element not interactable") through getLocation/getSize.
  // A string script: e2e's tsconfig has no DOM lib.
  const line: unknown = await browser.execute(`
    const cursor = document.querySelector(".cm-cursor-primary");
    if (cursor == null) return 0;
    const box = cursor.getBoundingClientRect();
    const middle = box.top + box.height / 2;
    const lines = Array.from(document.querySelectorAll(".cm-line"));
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i].getBoundingClientRect();
      if (middle >= line.top && middle <= line.bottom) return i + 1;
    }
    return 0;
  `);
  return Number(line);
}

/** Clicks `#run` and waits until the pane is no longer busy and shows statements. */
export async function runAndWait(): Promise<void> {
  await $("#run").click();
  const results = await $("#results");
  await browser.waitUntil(
    async () =>
      (await results.getAttribute("aria-busy")) !== "true" && (await $$("#results li.statement").length) > 0,
    { timeout: WAIT, timeoutMsg: "the run never answered" },
  );
}
