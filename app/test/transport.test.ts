import { Channel } from "@tauri-apps/api/core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { IpcTransport, SERVER_EXITED } from "../src/transport";

// mockIPC hands the invoke args over as they are, so server_start's payload
// carries the Channel object itself; calling its `onmessage` delivers a message.
let calls: { cmd: string; payload: unknown }[];
let channel: Channel<string> | undefined;

beforeEach(() => {
  calls = [];
  channel = undefined;
  mockIPC((cmd, payload) => {
    calls.push({ cmd, payload });
    if (cmd === "server_start") {
      channel = (payload as { onMessage: Channel<string> }).onMessage;
      return "/opt/cas-lsp";
    }
    return null;
  });
});

afterEach(() => {
  clearMocks();
});

async function started(): Promise<IpcTransport> {
  const transport = new IpcTransport();
  expect(await transport.start()).toBe("/opt/cas-lsp");
  expect(channel).toBeInstanceOf(Channel);
  return transport;
}

function deliver(message: string): void {
  channel!.onmessage(message);
}

describe("IpcTransport", () => {
  it("sends through server_send", async () => {
    const transport = await started();
    transport.send('{"jsonrpc":"2.0","id":1}');
    await Promise.resolve();
    expect(calls.at(-1)).toEqual({
      cmd: "server_send",
      payload: { message: '{"jsonrpc":"2.0","id":1}' },
    });
  });

  it("hands every message to every subscriber in order", async () => {
    const transport = await started();
    const a: string[] = [];
    const b: string[] = [];
    transport.subscribe((m) => a.push(m));
    transport.subscribe((m) => b.push(m));
    deliver("1");
    deliver("2");
    deliver("3");
    expect(a).toEqual(["1", "2", "3"]);
    expect(b).toEqual(["1", "2", "3"]);
  });

  it("routes the exit message to onExit and no subscriber", async () => {
    const transport = await started();
    const seen: string[] = [];
    const exits: [number | null, string][] = [];
    transport.subscribe((m) => seen.push(m));
    transport.onExit = (code, reason) => exits.push([code, reason]);
    deliver(
      JSON.stringify({ jsonrpc: "2.0", method: SERVER_EXITED, params: { code: 1, reason: "eof" } }),
    );
    deliver(
      JSON.stringify({ jsonrpc: "2.0", method: SERVER_EXITED, params: { code: null, reason: "signal" } }),
    );
    expect(seen).toEqual([]);
    expect(exits).toEqual([
      [1, "eof"],
      [null, "signal"],
    ]);
  });

  it("stops delivery on unsubscribe", async () => {
    const transport = await started();
    const seen: string[] = [];
    const handler = (m: string): void => {
      seen.push(m);
    };
    transport.subscribe(handler);
    deliver("1");
    transport.unsubscribe(handler);
    deliver("2");
    expect(seen).toEqual(["1"]);
  });
});
