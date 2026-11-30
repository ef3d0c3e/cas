import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type Results, createResults } from "../src/results";
import type { Range, RunResult, ShownResult, Statement } from "../src/types";

const MATHML_NS = "http://www.w3.org/1998/Math/MathML";

function range(line: number): Range {
  return { start: { line, character: 0 }, end: { line, character: 5 } };
}

function shownResult(fields: Partial<ShownResult>): ShownResult {
  return { input: "x + 1", evaluator: false, truncated: false, latex: null, mathml: null, ...fields };
}

function statement(line: number, fields: Partial<Statement> = {}): Statement {
  return { range: range(line), status: "ran", result: null, messages: [], ...fields };
}

function answer(statements: Statement[], version: number | null = 3): RunResult {
  return { version, stopped: null, statements };
}

let pane: HTMLElement;
let version: number | null;
let selected: Range[];
let results: Results;

beforeEach(() => {
  pane = document.createElement("section");
  document.body.append(pane);
  version = 3;
  selected = [];
  results = createResults(pane, { version: () => version, select: (r) => selected.push(r) });
});

afterEach(() => {
  pane.remove();
  vi.restoreAllMocks();
});

const items = (): HTMLElement[] => [...pane.querySelectorAll<HTMLElement>("li.statement")];

describe("results", () => {
  it("shows each status with its line, in the answer's order", () => {
    const statuses = ["ran", "skipped", "interrupted", "notRun"] as const;
    results.show(answer(statuses.map((status, i) => statement(i + 4, { status }))));
    expect(items().map((li) => li.dataset.status)).toEqual([...statuses]);
    expect(items().map((li) => li.dataset.line)).toEqual(["5", "6", "7", "8"]);
  });

  it("imports MathML, entities included, without innerHTML", () => {
    const setter = vi.spyOn(Element.prototype, "innerHTML", "set");
    const mathml =
      "<math mode='display' xmlns='http://www.w3.org/1998/Math/MathML'><mrow><mn>2</mn><mo>&it;</mo><mi>&pi;</mi></mrow></math>";
    results.show(answer([statement(0, { result: shownResult({ mathml }) })]));
    const math = pane.querySelector(".math > *");
    expect(math?.localName).toBe("math");
    expect(math?.namespaceURI).toBe(MATHML_NS);
    expect(math?.ownerDocument).toBe(document);
    expect(math?.textContent).toBe("2⁢π");
    expect(pane.querySelector("code.input")).toBeNull();
    expect(setter).not.toHaveBeenCalled();
  });

  it("falls back to the input text when the MathML does not parse", () => {
    const mathml = "<math xmlns='http://www.w3.org/1998/Math/MathML'><mi>x</mo></math>";
    results.show(answer([statement(0, { result: shownResult({ mathml }) })]));
    expect(pane.querySelector(".math")).toBeNull();
    expect(pane.querySelector("code.input")?.textContent).toBe("x + 1");
  });

  it("renders latex through KaTeX for mfenced and a script's bare-text mrow, else MathML", () => {
    const wrap = (body: string): string => `<math xmlns='http://www.w3.org/1998/Math/MathML'>${body}</math>`;
    const fenced = wrap("<mfenced><mi>x</mi><mo>+</mo><mn>1</mn></mfenced>");
    const script = wrap("<msub><mi>x</mi><mrow>1</mrow></msub>");
    const fraction = wrap("<mfrac><mi>x</mi><mrow> <mn>2</mn> </mrow></mfrac>");
    results.show(
      answer([
        statement(0, { result: shownResult({ mathml: fenced, latex: "\\left(x+1\\right)" }) }),
        statement(1, { result: shownResult({ mathml: script, latex: "x_{1}" }) }),
        statement(2, { result: shownResult({ mathml: fraction, latex: "\\frac{x}{2}" }) }),
        statement(3, { result: shownResult({ mathml: fenced, latex: null }) }),
      ]),
    );
    const [paren, sub, frac, bare] = items();
    for (const item of [paren, sub]) {
      expect(item.querySelector(".math .katex")).not.toBeNull();
      expect(item.querySelector(".math > math")).toBeNull();
    }
    for (const item of [frac, bare]) {
      expect(item.querySelector(".math .katex")).toBeNull();
      expect(item.querySelector(".math > math")?.getAttribute("display")).toBe("block");
    }
    expect(frac.querySelector(".math > math mfrac")).not.toBeNull();
    expect(bare.querySelector(".math > math mfenced")).not.toBeNull();
  });

  it("re-renders a .math wider than the pane as inline KaTeX when it has latex, else keeps it", () => {
    // jsdom lays nothing out: every `.math` reads 500 px of content in 100 px.
    vi.spyOn(Element.prototype, "scrollWidth", "get").mockReturnValue(500);
    vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(100);
    const mathml = "<math xmlns='http://www.w3.org/1998/Math/MathML'><mi>x</mi><mo>+</mo><mn>1</mn></math>";
    results.show(
      answer([
        statement(0, { result: shownResult({ mathml, latex: "x+1" }) }),
        statement(1, { result: shownResult({ mathml, latex: null }) }),
      ]),
    );
    const [long, bare] = items();
    const wrapped = long.querySelector(".math");
    expect(wrapped?.classList.contains("wrapped")).toBe(true);
    expect(wrapped?.querySelector(".katex")).not.toBeNull();
    expect(wrapped?.querySelector(".katex-display")).toBeNull();
    expect(long.querySelector(".math > math")).toBeNull();
    expect(bare.querySelector(".math")?.classList.contains("wrapped")).toBe(false);
    expect(bare.querySelector(".math > math")).not.toBeNull();
  });

  it("shows the input for null mathml, (cut) when truncated, and the input for evaluator results", () => {
    const mathml = "<math xmlns='http://www.w3.org/1998/Math/MathML'><mi>r</mi></math>";
    results.show(
      answer([
        statement(0, { result: shownResult({ mathml: null }) }),
        statement(1, { result: shownResult({ truncated: true }) }),
        statement(2, {
          result: shownResult({ input: "Rule[a, b]", evaluator: true, mathml }),
          messages: [{ severity: 3, range: range(2), message: "shown in the evaluator's notation", fix: null }],
        }),
      ]),
    );
    const [plain, cut, evaluator] = items();
    expect(plain.querySelector("code.input")?.textContent).toBe("x + 1");
    expect(plain.querySelector(".cut")).toBeNull();
    expect(cut.querySelector(".value")?.textContent).toBe("x + 1 (cut)");
    expect(evaluator.querySelector(".math")).toBeNull();
    expect(evaluator.querySelector("code.input")?.textContent).toBe("Rule[a, b]");
    expect(evaluator.querySelector(".message")?.textContent).toBe("shown in the evaluator's notation");
  });

  it("treats null result, latex, mathml and fix as absent", () => {
    results.show(
      answer([
        statement(0, { result: null }),
        statement(1, { result: shownResult({ latex: null, mathml: null }) }),
        statement(2, { messages: [{ severity: 1, range: range(2), message: "bad", fix: null }] }),
      ]),
    );
    const [quiet, plain, failing] = items();
    expect(quiet.querySelector(".value")).toBeNull();
    expect(quiet.textContent).toBe("1");
    expect(plain.querySelector("code.input")?.textContent).toBe("x + 1");
    expect(failing.querySelectorAll(".message")).toHaveLength(1);
  });

  it("marks message severities", () => {
    results.show(
      answer([
        statement(0, {
          messages: [1, 2, 3].map((severity) => ({
            severity: severity as 1 | 2 | 3,
            range: range(0),
            message: `m${severity}`,
            fix: null,
          })),
        }),
      ]),
    );
    const messages = [...pane.querySelectorAll<HTMLElement>(".message")];
    expect(messages.map((m) => [m.dataset.severity, m.textContent])).toEqual([
      ["1", "m1"],
      ["2", "m2"],
      ["3", "m3"],
    ]);
  });

  it("selects a statement's or a message's range only while fresh", () => {
    const messageRange: Range = { start: { line: 1, character: 7 }, end: { line: 1, character: 8 } };
    results.show(
      answer([statement(1, { messages: [{ severity: 1, range: messageRange, message: "e", fix: null }] })]),
    );
    items()[0].click();
    pane.querySelector<HTMLElement>(".message")!.click();
    expect(selected).toEqual([range(1), messageRange]);

    version = 4;
    results.edited();
    items()[0].click();
    pane.querySelector<HTMLElement>(".message")!.click();
    expect(selected).toHaveLength(2);
    expect(items()[0].title).toBe("the text has changed since this run");
  });

  it("adds stale for another version, on arrival and after an edit, and shows the label", () => {
    version = 5;
    results.show(answer([statement(0)], 4));
    expect(pane.classList.contains("stale")).toBe(true);
    expect(pane.querySelector<HTMLElement>(".stale-label")?.hidden).toBe(false);

    results.busy(true);
    results.show(answer([statement(0)], 5));
    expect(pane.classList.contains("stale")).toBe(false);
    expect(pane.querySelector<HTMLElement>(".stale-label")?.hidden).toBe(true);

    results.edited();
    expect(pane.classList.contains("stale")).toBe(true);
    expect(pane.querySelector(".stale-label")?.textContent).toBe("Edited since this run");
  });

  it("shows a failure atop the pane and keeps the old results, stale", () => {
    results.show(answer([statement(2)]));
    results.failed("the run failed: boom");
    expect(pane.firstElementChild?.textContent).toBe("The run failed: the run failed: boom");
    expect(items()).toHaveLength(1);
    expect(pane.classList.contains("stale")).toBe(true);
  });

  it("clears the pane", () => {
    results.show(answer([statement(0)]));
    results.clear();
    expect(items()).toHaveLength(0);
    expect(pane.classList.contains("stale")).toBe(false);
  });
});
