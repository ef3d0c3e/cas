// The symbols view (CAS-DOC-62 §4 Symbols view, §5): one `tr` per definition of a
// cas/symbols answer in the server's order (never re-sorted), with `data-name`,
// `data-kind` and cells name, kind, text. Stale as the results pane (results.ts):
// a stale or null range never moves the cursor.

import type { Definition, Range, SymbolsResult } from "./types";

const STALE_TITLE = "the text has changed since this run";
const UNKNOWN_TITLE = "position unknown";

/** What the view needs from the editor. */
export interface SymbolsTarget {
  /** The version last sent to the server; `null` before didOpen. */
  version(): number | null;
  select(range: Range): void;
}

export interface Symbols {
  /** A cas/symbols request is sent: an edit from now on keeps its answer stale. */
  asking(): void;
  /** The answer; `null` (document not open) shows an empty table and "No document". */
  show(answer: SymbolsResult | null): void;
  clear(): void;
  edited(): void;
}

export function createSymbols(container: HTMLElement, target: SymbolsTarget): Symbols {
  const label = document.createElement("p");
  label.className = "stale-label";
  label.textContent = "Edited since this run";
  const none = document.createElement("p");
  none.className = "no-document";
  none.textContent = "No document";
  const table = document.createElement("table");
  const body = document.createElement("tbody");
  table.append(body);

  let shown: SymbolsResult | null = null;
  let noDocument = false;
  // Set by an edit after the request was sent: the version alone misses an edit
  // lsp-client has not synced yet.
  let forced = false;
  let rows: { node: HTMLElement; range: Range | null }[] = [];

  const stale = (): boolean =>
    shown != null && (forced || shown.version == null || shown.version !== target.version());

  function render(): void {
    const isStale = stale();
    container.classList.toggle("stale", isStale);
    label.hidden = !isStale;
    for (const { node, range } of rows) {
      if (range == null) node.title = UNKNOWN_TITLE;
      else if (isStale) node.title = STALE_TITLE;
      else node.removeAttribute("title");
    }
    const children: HTMLElement[] = [];
    if (shown != null) children.push(label);
    if (noDocument) children.push(none);
    children.push(table);
    container.replaceChildren(...children);
  }

  function row(d: Definition): HTMLElement {
    const tr = document.createElement("tr");
    tr.setAttribute("data-name", d.name);
    tr.setAttribute("data-kind", d.kind);
    for (const text of [d.name, d.kind, d.text]) {
      const cell = document.createElement("td");
      cell.textContent = text;
      tr.append(cell);
    }
    const range = d.range ?? null;
    rows.push({ node: tr, range });
    tr.addEventListener("click", () => {
      if (range == null || stale()) return;
      target.select(range);
    });
    return tr;
  }

  function set(answer: SymbolsResult | null, missing: boolean): void {
    shown = answer;
    noDocument = missing;
    rows = [];
    body.replaceChildren(...(answer?.definitions ?? []).map(row));
    render();
  }

  render();
  return {
    asking() {
      forced = false;
    },
    show(answer) {
      set(answer, answer == null);
    },
    clear() {
      forced = false;
      set(null, false);
    },
    edited() {
      forced = true;
      render();
    },
  };
}
