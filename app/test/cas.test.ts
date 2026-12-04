import { describe, expect, it } from "vitest";
import { type CasClient, checkCapabilities, interrupt, plot, reset, run, symbols } from "../src/cas";
import type { InitializeResult } from "../src/types";

function initialized(experimental: InitializeResult["capabilities"]["experimental"]): InitializeResult {
  return {
    capabilities: experimental === undefined ? {} : { experimental },
    serverInfo: { name: "cas-lsp", version: "0.1.0" },
  };
}

describe("checkCapabilities", () => {
  it("passes version 1", () => {
    expect(checkCapabilities(initialized({ cas: { version: 1 } }))).toBeNull();
  });

  it.each([
    [{ cas: { version: 0 } }, "0"],
    [{ cas: { version: 2 } }, "2"],
    [{ cas: { version: "1" } }, '"1"'],
    [undefined, "none"],
  ])("rejects %j", (experimental, shown) => {
    expect(checkCapabilities(initialized(experimental))).toBe(
      `cas-lsp 0.1.0 speaks cas methods version ${shown}; this app needs 1`,
    );
  });
});

describe("the cas methods", () => {
  function recording(): { client: CasClient; sent: [string, string, unknown][] } {
    const sent: [string, string, unknown][] = [];
    const client: CasClient = {
      request<Params, Result>(method: string, params: Params): Promise<Result> {
        sent.push(["request", method, params]);
        return Promise.resolve(null as Result);
      },
      notification<Params>(method: string, params: Params): void {
        sent.push(["notification", method, params]);
      },
    };
    return { client, sent };
  }

  it("send the names and params of CAS-DOC-61 §17", async () => {
    const { client, sent } = recording();
    const uri = "untitled:Untitled-1";
    await run(client, uri);
    interrupt(client, uri);
    await reset(client, uri);
    await symbols(client, uri);
    const params = { textDocument: { uri } };
    expect(sent).toEqual([
      ["request", "cas/run", params],
      ["notification", "cas/interrupt", params],
      ["request", "cas/reset", params],
      ["request", "cas/symbols", params],
    ]);
  });

  it("send cas/plot with the version, ids and window of CAS-DOC-61 §24", async () => {
    const { client, sent } = recording();
    const uri = "untitled:Untitled-1";
    await plot(client, uri, 3, [0, 1], { x: [0.25, 1.5], y: [-1, 4] });
    expect(sent).toEqual([
      [
        "request",
        "cas/plot",
        { textDocument: { uri }, version: 3, ids: [0, 1], window: { x: [0.25, 1.5], y: [-1, 4] } },
      ],
    ]);
  });
});
