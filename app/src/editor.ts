// The editor component and its LSP client (CAS-DOC-62 §3, §11): CodeMirror 6
// with @codemirror/lsp-client 6.3.1 over IpcTransport. One document at a time:
// setDocument swaps it (didClose of the old URI, didOpen of the new), select
// jumps to an LSP range.

import { completionKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { lintGutter } from "@codemirror/lint";
import {
  LSPClient,
  findReferencesKeymap,
  formatKeymap,
  hoverTooltips,
  jumpToDefinitionKeymap,
  renameKeymap,
  serverCompletion,
  serverDiagnostics,
} from "@codemirror/lsp-client";
import { Compartment, EditorSelection } from "@codemirror/state";
import { EditorView, drawSelection, keymap, lineNumbers } from "@codemirror/view";
import { semanticTokens } from "./semantic";
import { signatureTooltip } from "./signature";

/** The language ID sent in didOpen. */
const LANGUAGE_ID = "cas";

export interface Editor {
  readonly view: EditorView;
  readonly client: LSPClient;
  text(): string;
  /** The version last sent to the server; `null` before didOpen. */
  version(): number | null;
  uri(): string;
  /** Sends pending changes to the server (client.request does not sync). */
  flush(): void;
  /** Replaces the document: didClose for the old URI, didOpen for `uri` with `text`. */
  setDocument(uri: string, text: string): void;
  /** Selects an LSP range (UTF-16 positions), scrolls it into view and focuses the editor. */
  select(range: LspRange): void;
  /** Calls `listener` after every change of the text (edits and setDocument). */
  onChange(listener: () => void): void;
}

/** An LSP range; `character` counts UTF-16 code units, as JavaScript strings do. */
export interface LspRange {
  start: { line: number; character: number };
  end: { line: number; character: number };
}

/** The client; connect it, then wait for `initializing`, before making the editor. */
export function createClient(): LSPClient {
  return new LSPClient({
    // languageServerExtensions() without its signatureHelp(), whose tooltip sits
    // above the line; signature.ts's sits below and marks the parameter (CAS-716).
    extensions: [
      serverCompletion(),
      hoverTooltips(),
      keymap.of([...formatKeymap, ...renameKeymap, ...jumpToDefinitionKeymap, ...findReferencesKeymap]),
      serverDiagnostics(),
      semanticTokens(),
      signatureTooltip(),
    ],
    // lsp-client has one timeout for every request (default 3000 ms), and a cas/run
    // may take longer. 2147483647 is setTimeout's maximum; a larger value fires at once.
    timeout: 2147483647,
  });
}

/** Makes the view in `parent`; its LSP plugin sends didOpen, so the client must be connected. */
export function createEditor(parent: HTMLElement, client: LSPClient, uri: string): Editor {
  // The LSP plugin sits in a compartment so setDocument can swap it: CodeMirror
  // destroys a plugin whose spec left the config (LSPPlugin.destroy sends
  // didClose) before it creates the new one (its constructor sends didOpen with
  // the document as it is after the transaction).
  const lsp = new Compartment();
  let current = uri;
  const listeners: (() => void)[] = [];
  const view = new EditorView({
    parent,
    extensions: [
      lineNumbers(),
      history(),
      drawSelection(),
      lintGutter(),
      keymap.of([...defaultKeymap, ...historyKeymap, ...completionKeymap]),
      lsp.of(client.plugin(uri, LANGUAGE_ID)),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) for (const listener of listeners) listener();
      }),
    ],
  });
  return {
    view,
    client,
    text: () => view.state.doc.toString(),
    version: () => client.workspace.getFile(current)?.version ?? null,
    uri: () => current,
    flush: () => client.sync(),
    setDocument(uri, text) {
      current = uri;
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: text },
        selection: { anchor: 0 },
        effects: lsp.reconfigure(client.plugin(uri, LANGUAGE_ID)),
      });
    },
    select(range) {
      // Clamped, so a range past the end of the text selects up to the end.
      const doc = view.state.doc;
      const offset = (p: LspRange["start"]): number => {
        const line = doc.line(Math.min(Math.max(p.line, 0) + 1, doc.lines));
        return Math.min(line.from + Math.max(p.character, 0), line.to);
      };
      const selection = EditorSelection.range(offset(range.start), offset(range.end));
      view.dispatch({ selection, effects: EditorView.scrollIntoView(selection, { y: "center" }) });
      view.focus();
    },
    onChange(listener) {
      listeners.push(listener);
    },
  };
}
