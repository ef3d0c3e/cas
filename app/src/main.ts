// The page (CAS-DOC-62 §3-§4): `#status`, `#run`, the `#server-exited` banner,
// `#editor` on the left and `#results` on the right. On load it starts cas-lsp,
// connects the editor's LSP client, checks the cas methods version and opens the
// editor on one untitled document.

import "./style.css";
import { checkCapabilities, casVersion, run } from "./cas";
import { type Editor, createClient, createEditor } from "./editor";
import { IpcTransport } from "./transport";
import type { InitializeResult, RunResult } from "./types";

const URI = "untitled:Untitled-1";

const transport = new IpcTransport();
const client = createClient();
let editor: Editor | null = null;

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

const status = element("span", { id: "status", role: "status" }, "Starting cas-lsp…");
const runButton = element("button", { id: "run", type: "button" }, "Run");
runButton.disabled = true;
const exitedText = element("span", {});
const restart = element("button", { id: "restart", type: "button" }, "Restart");
const exited = element("div", { id: "server-exited", role: "alert" });
exited.append(exitedText, " ", restart);
exited.hidden = true;
const toolbar = element("header", { id: "toolbar" });
toolbar.append(runButton, status);
const editorPane = element("div", { id: "editor" });
const results = element("section", { id: "results" });
const panes = element("main", { id: "panes" });
panes.append(editorPane, results);
document.body.append(toolbar, exited, panes);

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
  runButton.disabled = true;
  exited.hidden = true;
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
    // on a restart the client's workspace opens the same document again.
    editor ??= createEditor(editorPane, client, URI);
    runButton.disabled = problem != null;
  } catch (error) {
    capture?.cancel();
    status.textContent = `cas-lsp did not start: ${String(error)}`;
  }
}

// T6's precursor: results.ts replaces this rendering (CAS-DOC-62 §4-§6).
function showRun(answer: RunResult): void {
  const list = element("ol", {});
  for (const statement of answer.statements) {
    list.append(
      element(
        "li",
        {
          class: "statement",
          "data-line": String(statement.range.start.line + 1),
          "data-status": statement.status,
        },
        statement.result?.input ?? "",
      ),
    );
  }
  results.replaceChildren(list);
}

async function runDocument(): Promise<void> {
  if (editor == null) return;
  editor.flush();
  try {
    showRun(await run(client, editor.uri()));
  } catch (error) {
    results.textContent = `The run failed: ${error instanceof Error ? error.message : String(error)}`;
  }
}

transport.onExit = (code) => {
  exitedText.textContent = `cas-lsp stopped (exit code ${code ?? "none"}).`;
  exited.hidden = false;
};
restart.addEventListener("click", () => void connect());
runButton.addEventListener("click", () => void runDocument());

void connect();
