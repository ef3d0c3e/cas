// The results pane (CAS-DOC-62 §4-§6): one `li.statement` per statement of a
// cas/run answer, its value as MathML (parsed as XML and imported, never
// innerHTML) or as input text, its messages, and the stale display after an
// edit (§5). A stale or null range never moves the cursor. MathML of a kind
// WebKitGTK draws wrong (FALLBACK_KINDS) shows the `latex` through KaTeX; a
// result wider than the pane is re-rendered as inline KaTeX, which wraps (wrap).
// A statement with a null result shows its own text, dimmed (`span.source`,
// §19 CAS-714), cut from the text the run was asked on.

import katex from "katex";
import "katex/dist/katex.min.css";
import type { Message, Range, RunResult, ShownResult, Statement } from "./types";

const MATHML_NS = "http://www.w3.org/1998/Math/MathML";
const STALE_TITLE = "the text has changed since this run";
const UNKNOWN_TITLE = "position unknown";

/** What the pane needs from the editor. */
export interface ResultsTarget {
  /** The version last sent to the server; `null` before didOpen. */
  version(): number | null;
  select(range: Range): void;
}

export interface Results {
  /**
   * Replaces the pane with `answer`; stale on arrival if the text changed during the run.
   * `text` is the document as it stood at Run, the source of null-result rows.
   */
  show(answer: RunResult, text: string): void;
  /** "The run failed: <message>" atop the pane; the results shown stay, marked stale. */
  failed(message: string): void;
  /** Empties the pane (after a reset). */
  clear(): void;
  /** `aria-busy` while a run is pending; `true` also starts watching for edits made during the run. */
  busy(pending: boolean): void;
  /** The editor's text changed (or its document or server did): recheck staleness. */
  edited(): void;
}

/**
 * The named entities cas-lsp's MathML uses (crates/cas-lang/src/markup), as
 * code points: an XML parser knows only amp, lt, gt, quot and apos, so the rest
 * become numeric references before parsing. An unknown one stays and fails the
 * parse, which falls back to the input text.
 */
const ENTITIES: Record<string, number> = {
  af: 0x2061, it: 0x2062, ic: 0x2063, middot: 0xb7, minus: 0x2212, times: 0xd7,
  empty: 0x2205, ge: 0x2265, geq: 0x2265, leq: 0x2264, infin: 0x221e, int: 0x222b,
  sum: 0x2211, prod: 0x220f, part: 0x2202, larr: 0x2190, rarr: 0x2192,
  lceil: 0x2308, rceil: 0x2309, lfloor: 0x230a, rfloor: 0x230b,
  odot: 0x2299, ominus: 0x2296, oplus: 0x2295, prime: 0x2032, Prime: 0x2033,
  tprime: 0x2034, VerticalBar: 0x2223,
  alpha: 0x3b1, beta: 0x3b2, gamma: 0x3b3, delta: 0x3b4, epsilon: 0x3b5,
  varepsilon: 0x3f5, zeta: 0x3b6, eta: 0x3b7, theta: 0x3b8, kappa: 0x3ba,
  lambda: 0x3bb, mu: 0x3bc, nu: 0x3bd, xi: 0x3be, pi: 0x3c0, rho: 0x3c1,
  sigma: 0x3c3, tau: 0x3c4, phi: 0x3c6, varphi: 0x3d5, chi: 0x3c7, psi: 0x3c8,
  omega: 0x3c9, Beta: 0x392, Gamma: 0x393, Delta: 0x394, Theta: 0x398,
  Lambda: 0x39b, Xi: 0x39e, Pi: 0x3a0, Sigma: 0x3a3, Phi: 0x3a6, Psi: 0x3a8,
  Omega: 0x3a9,
};

/**
 * The MathML kinds WebKitGTK's MathML Core draws wrong (the T6 gallery, CAS-DOC-62 §6):
 * `mfenced` (not in MathML Core: parentheses and matrix brackets vanish) and a
 * script's `mrow` holding bare text (`<msub><mi>x</mi><mrow>1</mrow></msub>`,
 * the text is not drawn). A matched `mrow` counts only with a non-whitespace text
 * node as a direct child.
 */
export const FALLBACK_KINDS = "mfenced, msub > mrow, msup > mrow, msubsup > mrow";

/** Whether `math` holds an element of a FALLBACK_KINDS kind. */
export function failsMathml(math: Element): boolean {
  for (const node of math.querySelectorAll(FALLBACK_KINDS)) {
    if (node.localName !== "mrow") return true;
    for (const child of node.childNodes) {
      if (child.nodeType === Node.TEXT_NODE && (child.textContent ?? "").trim() !== "") return true;
    }
  }
  return false;
}

/** The `<math>` element of `mathml` imported into this document, or `null` when it does not parse. */
export function parseMathml(mathml: string): Element | null {
  const xml = mathml.replace(/&([A-Za-z]+);/g, (whole, name: string) => {
    const code = ENTITIES[name];
    return code == null ? whole : `&#x${code.toString(16)};`;
  });
  const parsed = new DOMParser().parseFromString(xml, "application/xml");
  const root = parsed.documentElement;
  if (root == null || root.localName !== "math" || root.namespaceURI !== MATHML_NS) return null;
  if (parsed.getElementsByTagName("parsererror").length > 0) return null;
  return document.importNode(root, true);
}

/** Each `.math` container's latex, for the inline re-render of one too wide for the pane (wrap). */
const latexOf = new WeakMap<HTMLElement, string>();

function value(result: ShownResult): HTMLElement {
  const box = document.createElement("div");
  box.className = "value";
  const math = result.evaluator || result.mathml == null ? null : parseMathml(result.mathml);
  if (math != null) {
    const container = document.createElement("div");
    container.className = "math";
    if (result.latex != null) latexOf.set(container, result.latex);
    if (result.latex != null && failsMathml(math)) {
      katex.render(result.latex, container, { throwOnError: false, displayMode: true });
    } else {
      // The server's Display kind: without it WebKit draws ∑ and ∫ at inline size.
      math.setAttribute("display", "block");
      container.append(math);
    }
    box.append(container);
    return box;
  }
  const input = document.createElement("code");
  input.className = "input";
  input.textContent = result.input;
  box.append(input);
  if (result.truncated) {
    const cut = document.createElement("span");
    cut.className = "cut";
    cut.textContent = " (cut)";
    box.append(cut);
  }
  return box;
}

/**
 * Measured once the list is in the page: a `.math` wider than the pane is
 * re-rendered as inline KaTeX, which breaks at top-level operators and relations
 * (display mode never breaks; `\displaystyle` would keep it from breaking), and
 * gets class `wrapped`. One without latex keeps its scroll.
 */
function wrap(list: HTMLElement): void {
  for (const container of list.querySelectorAll<HTMLElement>(".math:not(.wrapped)")) {
    const latex = latexOf.get(container);
    if (latex == null || container.scrollWidth <= container.clientWidth) continue;
    katex.render(latex, container, { throwOnError: false, displayMode: false });
    container.classList.add("wrapped");
  }
}

/**
 * `figure.graphic` for a statement whose result has graphics (graphs.ts, §15),
 * shown in place of its value; absent (vitest), the value is shown.
 */
/**
 * The text of `range` in `text` (LSP positions, UTF-16), whitespace runs as one
 * space, trimmed; a range past the text is clamped. A `;` right after the range
 * (same line, spaces between) is kept: the server's range stops before a quiet
 * statement's `;`, and the row shows why the statement printed nothing.
 */
export function sourceText(text: string, range: Range): string {
  const lines = text.split("\n");
  const offset = (p: Range["start"]): number => {
    if (p.line >= lines.length) return text.length;
    const line = Math.max(p.line, 0);
    let start = 0;
    for (let i = 0; i < line; i++) start += lines[i]!.length + 1;
    return start + Math.min(Math.max(p.character, 0), lines[line]!.length);
  };
  const end = offset(range.end);
  const semicolon = /^[ \t]*;/.exec(text.slice(end))?.[0].length ?? 0;
  return text.slice(offset(range.start), end + semicolon).replace(/\s+/g, " ").trim();
}

export type GraphicRow = (line: number, result: ShownResult) => HTMLElement;

export function createResults(pane: HTMLElement, target: ResultsTarget, graphic?: GraphicRow): Results {
  const error = document.createElement("p");
  error.className = "run-error";
  error.setAttribute("role", "alert");
  const label = document.createElement("p");
  label.className = "stale-label";
  label.textContent = "Edited since this run";
  const list = document.createElement("ol");
  list.className = "statements";

  let shown: RunResult | null = null;
  // The document as it stood at the shown run.
  let source = "";
  // Set by an edit after the run started, or by a failed run: the version alone
  // misses an edit lsp-client has not synced yet (it bumps the version on sync).
  let forced = false;
  // The clickable rows and the ranges they select.
  let rows: { node: HTMLElement; range: Range | null }[] = [];

  const stale = (): boolean =>
    shown != null && (forced || shown.version == null || shown.version !== target.version());

  function render(): void {
    const isStale = stale();
    pane.classList.toggle("stale", isStale);
    label.hidden = !isStale;
    for (const { node, range } of rows) {
      if (range == null) node.title = UNKNOWN_TITLE;
      else if (isStale) node.title = STALE_TITLE;
      else node.removeAttribute("title");
    }
    const children: HTMLElement[] = [];
    if (error.textContent !== "") children.push(error);
    if (shown != null) children.push(label, list);
    pane.replaceChildren(...children);
    if (shown != null) wrap(list);
  }

  function clickable(node: HTMLElement, range: Range | null): void {
    rows.push({ node, range });
    node.addEventListener("click", (event) => {
      event.stopPropagation();
      if (range == null || stale()) return;
      target.select(range);
    });
  }

  function message(m: Message): HTMLElement {
    const node = document.createElement("div");
    node.className = "message";
    node.setAttribute("data-severity", String(m.severity));
    node.textContent = m.message;
    clickable(node, m.range ?? null);
    return node;
  }

  function statement(s: Statement): HTMLElement {
    const item = document.createElement("li");
    item.className = "statement";
    item.setAttribute("data-status", s.status);
    item.setAttribute("data-line", String(s.range.start.line + 1));
    const line = document.createElement("span");
    line.className = "line";
    line.textContent = String(s.range.start.line + 1);
    item.append(line);
    if (s.status !== "ran") {
      const status = document.createElement("span");
      status.className = "status";
      status.textContent = s.status;
      item.append(status);
    }
    if (s.result != null) {
      const drawn = graphic != null && (s.result.graphics?.length ?? 0) > 0;
      item.append(drawn ? graphic(s.range.start.line + 1, s.result) : value(s.result));
    } else {
      const text = sourceText(source, s.range);
      if (text !== "") {
        const node = document.createElement("span");
        node.className = "source";
        node.textContent = text;
        item.classList.add("quiet");
        item.append(node);
      }
    }
    for (const m of s.messages ?? []) item.append(message(m));
    clickable(item, s.range ?? null);
    return item;
  }

  return {
    show(answer, text) {
      shown = answer;
      source = text;
      error.textContent = "";
      rows = [];
      list.replaceChildren(...answer.statements.map(statement));
      render();
    },
    failed(text) {
      error.textContent = `The run failed: ${text}`;
      forced = true;
      render();
    },
    clear() {
      shown = null;
      forced = false;
      error.textContent = "";
      rows = [];
      list.replaceChildren();
      render();
    },
    busy(pending) {
      if (pending) {
        pane.setAttribute("aria-busy", "true");
        forced = false;
      } else {
        pane.removeAttribute("aria-busy");
      }
    },
    edited() {
      forced = true;
      render();
    },
  };
}
