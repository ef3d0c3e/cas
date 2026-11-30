// The editor component and its LSP client (CAS-DOC-62 §3, §11): CodeMirror 6
// with @codemirror/lsp-client 6.3.1 over IpcTransport. T4 has one untitled
// document; T5 adds setDocument and select.

import { completionKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { lintGutter } from "@codemirror/lint";
import { LSPClient, languageServerExtensions } from "@codemirror/lsp-client";
import { EditorView, drawSelection, keymap, lineNumbers } from "@codemirror/view";
import { semanticTokens } from "./semantic";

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
}

/** The client; connect it, then wait for `initializing`, before making the editor. */
export function createClient(): LSPClient {
  return new LSPClient({
    extensions: [...languageServerExtensions(), semanticTokens()],
    // lsp-client has one timeout for every request (default 3000 ms), and a cas/run
    // may take longer. 2147483647 is setTimeout's maximum; a larger value fires at once.
    timeout: 2147483647,
  });
}

/** Makes the view in `parent`; its LSP plugin sends didOpen, so the client must be connected. */
export function createEditor(parent: HTMLElement, client: LSPClient, uri: string): Editor {
  const view = new EditorView({
    parent,
    extensions: [
      lineNumbers(),
      history(),
      drawSelection(),
      lintGutter(),
      keymap.of([...defaultKeymap, ...historyKeymap, ...completionKeymap]),
      client.plugin(uri, LANGUAGE_ID),
    ],
  });
  return {
    view,
    client,
    text: () => view.state.doc.toString(),
    version: () => client.workspace.getFile(uri)?.version ?? null,
    uri: () => uri,
    flush: () => client.sync(),
  };
}
