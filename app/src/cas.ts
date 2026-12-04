// cas-lsp's own methods (CAS-DOC-61 §17-18) over the client's public request
// and notification, and the methods-version check made at startup (CAS-DOC-62 §4).

import type {
  InitializeResult,
  PlotParams,
  PlotResult,
  PlotWindow,
  RunParams,
  RunResult,
  SymbolsResult,
} from "./types";

/** The two public calls of the editor's LSP client that cas.ts uses. */
export interface CasClient {
  request<Params, Result>(method: string, params: Params): Promise<Result>;
  notification<Params>(method: string, params: Params): void;
}

/** The cas methods version this app speaks. */
export const CAS_VERSION = 1;

/** The server's cas methods version, `undefined` when it offers none. */
export function casVersion(result: InitializeResult): unknown {
  return result.capabilities.experimental?.cas?.version;
}

/** `null` when the server speaks cas methods version 1, otherwise the text `#status` shows. */
export function checkCapabilities(result: InitializeResult): string | null {
  const version = casVersion(result);
  if (version === CAS_VERSION) return null;
  const shown = version == null ? "none" : JSON.stringify(version);
  return `cas-lsp ${result.serverInfo?.version ?? "unknown"} speaks cas methods version ${shown}; this app needs ${CAS_VERSION}`;
}

function document(uri: string): { textDocument: { uri: string } } {
  return { textDocument: { uri } };
}

export function run(client: CasClient, uri: string): Promise<RunResult> {
  return client.request<RunParams, RunResult>("cas/run", document(uri));
}

/** A notification: the pending cas/run answers with `stopped: "interrupted"`. */
export function interrupt(client: CasClient, uri: string): void {
  client.notification("cas/interrupt", document(uri));
}

export function reset(client: CasClient, uri: string): Promise<null> {
  return client.request<{ textDocument: { uri: string } }, null>("cas/reset", document(uri));
}

/** Re-samples the kept graphics `ids` of run `version` to `window` (CAS-DOC-61 §24, CAS-DOC-62 §16). */
export function plot(
  client: CasClient,
  uri: string,
  version: number,
  ids: number[],
  window: PlotWindow,
): Promise<PlotResult> {
  return client.request<PlotParams, PlotResult>("cas/plot", { ...document(uri), version, ids, window });
}

export function symbols(client: CasClient, uri: string): Promise<SymbolsResult | null> {
  return client.request<{ textDocument: { uri: string } }, SymbolsResult | null>(
    "cas/symbols",
    document(uri),
  );
}
