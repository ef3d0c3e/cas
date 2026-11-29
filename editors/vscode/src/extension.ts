// The cas-lsp client: starts the language server over stdio for cas documents,
// and the Run and Stop commands (CAS-DOC-61 §23).
import { ProgressLocation, commands, window, workspace } from "vscode";
import type { ExtensionContext } from "vscode";
import { LSPErrorCodes, LanguageClient, ResponseError, TransportKind } from "vscode-languageclient/node";

let client: LanguageClient | undefined;

// The part of `cas/run`'s result (§17) the commands read.
interface RunResult {
  stopped: string | null;
}

export async function activate(context: ExtensionContext): Promise<void> {
  const path = workspace.getConfiguration("cas").get<string>("server.path", "cas-lsp");
  client = new LanguageClient(
    "cas",
    "CAS language server",
    { command: path, transport: TransportKind.stdio },
    { documentSelector: [{ language: "cas" }] },
  );
  context.subscriptions.push(
    commands.registerCommand("cas.runDocument", runDocument),
    commands.registerCommand("cas.stop", stop),
  );
  await client.start();
}

export async function deactivate(): Promise<void> {
  await client?.stop();
}

// Runs the active cas document, or its selection, through `cas.run`, which
// the client registered from the server's executeCommandProvider. The
// results show as inlay hints after the server's refresh.
async function runDocument(): Promise<void> {
  const editor = window.activeTextEditor;
  if (client === undefined || editor === undefined || editor.document.languageId !== "cas") {
    return;
  }
  const uri = editor.document.uri.toString();
  // The client offers only utf-16, so the server negotiated it.
  const args: unknown[] = editor.selection.isEmpty
    ? [uri]
    : [uri, client.code2ProtocolConverter.asRange(editor.selection)];
  try {
    const result = await window.withProgress(
      { location: ProgressLocation.Window, title: "CAS: running" },
      () => commands.executeCommand<RunResult | null>("cas.run", ...args),
    );
    if (result?.stopped) {
      window.setStatusBarMessage("CAS: stopped", 5000);
    }
  } catch (error) {
    // A cancelled run says nothing; the client turns -32800 into a cancellation.
    if (error instanceof ResponseError && error.code !== LSPErrorCodes.RequestCancelled) {
      void window.showErrorMessage(error.message);
    }
  }
}

// Interrupts the active cas document's runs (`cas/interrupt`).
async function stop(): Promise<void> {
  const editor = window.activeTextEditor;
  if (client === undefined || editor === undefined || editor.document.languageId !== "cas") {
    return;
  }
  await client.sendNotification("cas/interrupt", {
    textDocument: { uri: editor.document.uri.toString() },
  });
}
