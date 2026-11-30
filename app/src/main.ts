// The page (CAS-DOC-62 §3-§4). T3's shell: `#status` and the `#server-exited`
// banner. On load it starts cas-lsp, initializes it and checks the cas methods
// version. Until T4 brings the editor's LSP client, the initialize request is
// sent here by hand over the transport.

import "./style.css";
import { checkCapabilities, casVersion } from "./cas";
import { IpcTransport } from "./transport";
import type { InitializeResult } from "./types";

const transport = new IpcTransport();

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
const exitedText = element("span", {});
const restart = element("button", { id: "restart", type: "button" }, "Restart");
const exited = element("div", { id: "server-exited", role: "alert" });
exited.append(exitedText, " ", restart);
exited.hidden = true;
const toolbar = element("header", { id: "toolbar" });
toolbar.append(status);
document.body.append(toolbar, exited);

/** Sends `initialize` and resolves with its result (id 1, the only request T3 makes). */
function initialize(): Promise<InitializeResult> {
  return new Promise((resolve, reject) => {
    const handler = (message: string): void => {
      const parsed = JSON.parse(message) as {
        id?: unknown;
        result?: InitializeResult;
        error?: { message: string };
      };
      if (parsed.id !== 1) return;
      transport.unsubscribe(handler);
      if (parsed.result != null) resolve(parsed.result);
      else reject(new Error(parsed.error?.message ?? "initialize failed"));
    };
    transport.subscribe(handler);
    transport.send(
      JSON.stringify({
        jsonrpc: "2.0",
        id: 1,
        method: "initialize",
        params: { processId: null, rootUri: null, clientInfo: { name: "cas-app" }, capabilities: {} },
      }),
    );
  });
}

async function connect(): Promise<void> {
  status.removeAttribute("data-cas-version");
  status.textContent = "Starting cas-lsp…";
  exited.hidden = true;
  try {
    const path = await transport.start();
    status.title = path;
    const result = await initialize();
    transport.send(JSON.stringify({ jsonrpc: "2.0", method: "initialized", params: {} }));
    const problem = checkCapabilities(result);
    status.textContent = problem ?? `cas-lsp ${result.serverInfo?.version ?? "unknown"}`;
    const version = casVersion(result);
    status.setAttribute("data-cas-version", version == null ? "none" : String(version));
  } catch (error) {
    status.textContent = `cas-lsp did not start: ${String(error)}`;
  }
}

transport.onExit = (code) => {
  exitedText.textContent = `cas-lsp stopped (exit code ${code ?? "none"}).`;
  exited.hidden = false;
};
restart.addEventListener("click", () => void connect());

void connect();
