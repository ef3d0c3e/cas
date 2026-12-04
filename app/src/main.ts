// The page (CAS-DOC-62 §3-§4): `#open`, `#save`, `#run`, `#stop`, `#reset`,
// `#status`, the `#server-exited` banner, `#editor` on the left and, on the right,
// `#results` (results.ts) above `#symbols` (symbols.ts), and the graph view
// `#graph` (graphs.ts) as a third column while open. On
// load it starts cas-lsp, connects the editor's LSP client, checks the cas methods
// version and opens the editor on one untitled document; Open and Save (files.ts)
// switch it to a file. `span#file` names the document and marks unsaved
// changes; the window title follows it (title.ts).

import "./style.css";
import { Text } from "@codemirror/state";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { checkCapabilities, casVersion, interrupt, plot, reset, run, symbols } from "./cas";
import { type Editor, createClient, createEditor } from "./editor";
import { exportImage, openDocument, saveDocument } from "./files";
import { createGraphs } from "./graphs";
import { createResults } from "./results";
import { createSymbols } from "./symbols";
import { fileTitle } from "./title";
import { IpcTransport } from "./transport";
import type { InitializeResult } from "./types";

const URI = "untitled:Untitled-1";

const transport = new IpcTransport();
const client = createClient();
let editor: Editor | null = null;
/** A cas/run is pending: Run is disabled and Stop enabled. */
let pending = false;
/** The version check passed: Run, Stop and Reset may be enabled. */
let usable = false;
/** The document's file, `null` while untitled. */
let filePath: string | null = null;
/** The text last opened or saved; the document is dirty when it differs. */
let savedText: Text = Text.empty;

function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attributes: Record<string, string>,
  text = "",
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  node.textContent = text;
  return node;
}

const fileLabel = element("span", { id: "file" });
const status = element("span", { id: "status", role: "status" }, "Starting cas-lsp…");
const openButton = element("button", { id: "open", type: "button" }, "Open");
const saveButton = element("button", { id: "save", type: "button" }, "Save");
openButton.disabled = true;
saveButton.disabled = true;
const runButton = element("button", { id: "run", type: "button" }, "Run");
runButton.disabled = true;
const stopButton = element("button", { id: "stop", type: "button" }, "Stop");
stopButton.disabled = true;
const resetButton = element("button", { id: "reset", type: "button" }, "Reset");
resetButton.disabled = true;
const exitedText = element("span", {});
const restart = element("button", { id: "restart", type: "button" }, "Restart");
const exited = element("div", { id: "server-exited", role: "alert" });
exited.append(exitedText, " ", restart);
exited.hidden = true;
const toolbar = element("header", { id: "toolbar" });
toolbar.append(openButton, saveButton, runButton, stopButton, resetButton, fileLabel, status);
const editorPane = element("div", { id: "editor" });
const results = element("section", { id: "results" });
const symbolsPane = element("section", { id: "symbols" });
const side = element("div", { id: "side" });
side.append(results, symbolsPane);
const panes = element("main", { id: "panes" });
panes.append(editorPane, side);
document.body.append(toolbar, exited, panes);
const graphs = createGraphs(panes, {
  plot: (version, ids, window) =>
    editor == null ? Promise.reject(new Error("no document")) : plot(client, editor.uri(), version, ids, window),
  plotting: () => updateButtons(),
  exportImage,
});
const shown = createResults(
  results,
  {
    version: () => editor?.version() ?? null,
    select: (range) => editor?.select(range),
  },
  (line, result) => graphs.inline(line, result),
);
const symbolsView = createSymbols(symbolsPane, {
  version: () => editor?.version() ?? null,
  select: (range) => editor?.select(range),
});

/** `span#file` and the window title, from the path and whether the text differs from the saved text. */
function updateTitle(): void {
  const { label, title, dirty } = fileTitle(filePath, editor?.view.state.doc ?? Text.empty, savedText);
  fileLabel.textContent = label;
  fileLabel.title = filePath ?? label;
  if (dirty) fileLabel.setAttribute("data-dirty", "true");
  else fileLabel.removeAttribute("data-dirty");
  if (document.title === title) return;
  // WebDriver reads the page title; Tauri does not copy it to the window.
  document.title = title;
  try {
    getCurrentWindow()
      .setTitle(title)
      .catch(() => {});
  } catch {
    // Outside Tauri (no window to name).
  }
}

function updateButtons(): void {
  runButton.disabled = !usable || pending;
  // Stop also interrupts an out cas/plot (CAS-DOC-62 §16).
  stopButton.disabled = !usable || !(pending || graphs.plotting());
  resetButton.disabled = !usable || pending;
}

/**
 * The initialize result, read off the transport: lsp-client keeps only its
 * capabilities and drops serverInfo, which `#status` shows. Subscribe before
 * `client.connect` sends initialize; the first message with
 * `result.capabilities` is the answer.
 */
function captureInitialize(): { result: Promise<InitializeResult>; cancel: () => void } {
  let handler: (message: string) => void = () => {};
  const result = new Promise<InitializeResult>((resolve) => {
    handler = (message) => {
      const parsed = JSON.parse(message) as { result?: Partial<InitializeResult> | null };
      if (parsed.result?.capabilities == null) return;
      transport.unsubscribe(handler);
      resolve(parsed.result as InitializeResult);
    };
  });
  transport.subscribe(handler);
  return { result, cancel: () => transport.unsubscribe(handler) };
}

async function connect(): Promise<void> {
  status.removeAttribute("data-cas-version");
  status.textContent = "Starting cas-lsp…";
  usable = false;
  updateButtons();
  exited.hidden = true;
  // A restarted server has none of the shown run's session (§5).
  shown.edited();
  symbolsView.edited();
  if (client.connected) client.disconnect();
  let capture: { result: Promise<InitializeResult>; cancel: () => void } | null = null;
  try {
    const path = await transport.start();
    status.title = path;
    capture = captureInitialize();
    client.connect(transport);
    await client.initializing;
    const result = await capture.result;
    const problem = checkCapabilities(result);
    status.textContent = problem ?? `cas-lsp ${result.serverInfo?.version ?? "unknown"}`;
    const version = casVersion(result);
    status.setAttribute("data-cas-version", version == null ? "none" : String(version));
    // The view's plugin sends didOpen, so it is made once the client is connected;
    // on a restart the client's workspace opens the current document again (its
    // URI and text, whatever Open or Save made them).
    if (editor == null) {
      editor = createEditor(editorPane, client, URI);
      editor.onChange(() => {
        shown.edited();
        symbolsView.edited();
        updateTitle();
      });
    }
    openButton.disabled = false;
    saveButton.disabled = false;
    usable = problem == null;
    updateButtons();
  } catch (error) {
    capture?.cancel();
    status.textContent = `cas-lsp did not start: ${String(error)}`;
  }
}

async function runDocument(): Promise<void> {
  if (editor == null || pending) return;
  editor.flush();
  // The text the run is asked on, for the rows with no result (CAS-714).
  const text = editor.text();
  pending = true;
  graphs.runPending(true);
  updateButtons();
  shown.busy(true);
  const before = status.textContent;
  status.textContent = "Running…";
  try {
    const answer = await run(client, editor.uri());
    graphs.show(answer);
    shown.show(answer, text);
    await showSymbols(editor.uri());
  } catch (error) {
    shown.failed(error instanceof Error ? error.message : String(error));
  } finally {
    pending = false;
    graphs.runPending(false);
    shown.busy(false);
    if (status.textContent === "Running…") status.textContent = before;
    updateButtons();
  }
}

/** cas/symbols after a run or reset answer (§4); a failure shows in `#status`. */
async function showSymbols(uri: string): Promise<void> {
  symbolsView.asking();
  try {
    symbolsView.show(await symbols(client, uri));
  } catch (error) {
    status.textContent = `Symbols failed: ${error instanceof Error ? error.message : String(error)}`;
  }
}

/**
 * cas/interrupt: the pending cas/run answers with `stopped: "interrupted"` (§4),
 * an out cas/plot with -32800 (§16).
 */
function stopRun(): void {
  if (editor == null || !(pending || graphs.plotting())) return;
  graphs.stop();
  interrupt(client, editor.uri());
}

/** cas/reset; its null answer clears the pane (§4). */
async function resetSession(): Promise<void> {
  if (editor == null) return;
  try {
    await reset(client, editor.uri());
    shown.clear();
    graphs.clear();
    await showSymbols(editor.uri());
  } catch (error) {
    status.textContent = `Reset failed: ${error instanceof Error ? error.message : String(error)}`;
  }
}

/**
 * Runs Open or Save; a failure (unreadable file, dialog error) shows in `#status`.
 * A done action names the document and makes its text the saved text: Open's
 * text after it, Save's as it was written.
 */
async function fileAction(action: (editor: Editor) => Promise<string | null>, name: string): Promise<void> {
  if (editor == null) return;
  const before = editor.view.state.doc;
  try {
    const path = await action(editor);
    if (path == null) return;
    filePath = path;
    savedText = action === saveDocument ? before : editor.view.state.doc;
    updateTitle();
  } catch (error) {
    status.textContent = `${name} failed: ${error instanceof Error ? error.message : String(error)}`;
  }
}

transport.onExit = (code) => {
  exitedText.textContent = `cas-lsp stopped (exit code ${code ?? "none"}).`;
  exited.hidden = false;
};
restart.addEventListener("click", () => void connect());
openButton.addEventListener("click", () => void fileAction(openDocument, "Open"));
saveButton.addEventListener("click", () => void fileAction(saveDocument, "Save"));
runButton.addEventListener("click", () => void runDocument());
stopButton.addEventListener("click", () => stopRun());
resetButton.addEventListener("click", () => void resetSession());

updateTitle();
void connect();
