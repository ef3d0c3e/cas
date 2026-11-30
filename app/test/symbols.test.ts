import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { type Symbols, createSymbols } from "../src/symbols";
import type { Definition, Range, SymbolsResult } from "../src/types";

function range(line: number): Range {
  return { start: { line, character: 0 }, end: { line, character: 5 } };
}

function definition(name: string, kind: Definition["kind"], text: string, r: Range | null): Definition {
  return { name, kind, text, range: r };
}

function answer(definitions: Definition[], version: number | null = 3): SymbolsResult {
  return { version, definitions };
}

const F = definition("f", "rule", "f(x) := x^2 + 1", range(0));
const Y = definition("y", "value", "10", range(1));

let pane: HTMLElement;
let version: number | null;
let selected: Range[];
let symbols: Symbols;

function rows(): HTMLTableRowElement[] {
  return Array.from(pane.querySelectorAll<HTMLTableRowElement>("tr[data-name]"));
}

function label(): HTMLElement | null {
  return pane.querySelector<HTMLElement>(".stale-label");
}

beforeEach(() => {
  pane = document.createElement("section");
  document.body.append(pane);
  version = 3;
  selected = [];
  symbols = createSymbols(pane, { version: () => version, select: (r) => selected.push(r) });
});

afterEach(() => {
  pane.remove();
});

describe("symbols view", () => {
  it("keeps the server's order and draws kinds and cells", () => {
    const a = definition("a", "assumption", "x > 0", range(2));
    symbols.show(answer([Y, F, a]));
    expect(rows().map((r) => r.dataset.name)).toEqual(["y", "f", "a"]);
    expect(rows().map((r) => r.dataset.kind)).toEqual(["value", "rule", "assumption"]);
    expect(Array.from(rows()[1]!.cells).map((c) => c.textContent)).toEqual(["f", "rule", "f(x) := x^2 + 1"]);
    expect(pane.classList.contains("stale")).toBe(false);
    expect(label()?.hidden).toBe(true);
  });

  it("selects a fresh row's range on click", () => {
    symbols.show(answer([F, Y]));
    rows()[1]!.click();
    expect(selected).toEqual([range(1)]);
    expect(rows()[1]!.hasAttribute("title")).toBe(false);
  });

  it("titles a null range and does not select it", () => {
    symbols.show(answer([definition("g", "rule", "g(x) := x", null)]));
    expect(rows()[0]!.title).toBe("position unknown");
    rows()[0]!.click();
    expect(selected).toEqual([]);
  });

  it("is stale when the version differs or is null", () => {
    symbols.show(answer([F], 2));
    expect(pane.classList.contains("stale")).toBe(true);
    expect(label()?.hidden).toBe(false);
    expect(label()?.textContent).toBe("Edited since this run");
    expect(rows()[0]!.title).toBe("the text has changed since this run");
    rows()[0]!.click();
    expect(selected).toEqual([]);

    symbols.show(answer([F], null));
    expect(pane.classList.contains("stale")).toBe(true);
  });

  it("is stale after an edit and stops jumping", () => {
    symbols.show(answer([F]));
    symbols.edited();
    expect(pane.classList.contains("stale")).toBe(true);
    expect(rows()[0]!.title).toBe("the text has changed since this run");
    rows()[0]!.click();
    expect(selected).toEqual([]);
  });

  it("keeps an answer stale after an edit made during its request", () => {
    symbols.show(answer([F]));
    symbols.edited();
    symbols.asking();
    symbols.edited();
    symbols.show(answer([F]));
    expect(pane.classList.contains("stale")).toBe(true);
  });

  it("is fresh after asking() then an answer with no edit", () => {
    symbols.show(answer([F]));
    symbols.edited();
    symbols.asking();
    symbols.show(answer([F]));
    expect(pane.classList.contains("stale")).toBe(false);
  });

  it("shows an empty table and No document for a null answer", () => {
    symbols.show(answer([F]));
    symbols.show(null);
    expect(rows()).toEqual([]);
    expect(pane.querySelector("table")).not.toBeNull();
    expect(pane.textContent).toContain("No document");
    expect(pane.classList.contains("stale")).toBe(false);
  });

  it("shows an empty table for no definitions (after a reset)", () => {
    symbols.show(answer([F, Y]));
    symbols.show(answer([]));
    expect(rows()).toEqual([]);
    expect(pane.querySelector("table")).not.toBeNull();
    expect(pane.textContent).not.toContain("No document");
  });
});
