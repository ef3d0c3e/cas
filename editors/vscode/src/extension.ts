// The cas-lsp client: starts the language server over stdio for cas documents.
import { workspace } from "vscode";
import { LanguageClient, TransportKind } from "vscode-languageclient/node";

let client: LanguageClient | undefined;

export async function activate(): Promise<void> {
  const path = workspace.getConfiguration("cas").get<string>("server.path", "cas-lsp");
  client = new LanguageClient(
    "cas",
    "CAS language server",
    { command: path, transport: TransportKind.stdio },
    { documentSelector: [{ language: "cas" }] },
  );
  await client.start();
}

export async function deactivate(): Promise<void> {
  await client?.stop();
}
