// The editor client's Transport over Tauri's IPC (CAS-DOC-62 §2-§3): the
// server's messages arrive whole on a Channel, and `server_send` writes one.
// The only module that touches Tauri's IPC, apart from files.ts.

import { Channel, invoke } from "@tauri-apps/api/core";

export const SERVER_EXITED = "cas-app/serverExited";

type Handler = (value: string) => void;

export class IpcTransport {
  private handlers: Handler[] = [];

  /** Called once when the server ends; the message never reaches a subscriber. */
  onExit: (code: number | null, reason: string) => void = () => {};

  /** Starts (or restarts) cas-lsp and returns the path of the binary started. */
  async start(): Promise<string> {
    const channel = new Channel<string>();
    channel.onmessage = (message) => this.receive(message);
    return invoke<string>("server_start", { onMessage: channel });
  }

  send(message: string): void {
    invoke("server_send", { message }).catch((error: unknown) => {
      console.error(`server_send: ${String(error)}`);
    });
  }

  subscribe(handler: Handler): void {
    this.handlers.push(handler);
  }

  unsubscribe(handler: Handler): void {
    this.handlers = this.handlers.filter((h) => h !== handler);
  }

  private receive(message: string): void {
    if (message.includes(SERVER_EXITED)) {
      const parsed = JSON.parse(message) as {
        method?: string;
        params?: { code: number | null; reason: string };
      };
      if (parsed.method === SERVER_EXITED && parsed.params != null) {
        this.onExit(parsed.params.code, parsed.params.reason);
        return;
      }
    }
    for (const handler of [...this.handlers]) handler(message);
  }
}
