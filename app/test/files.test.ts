import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { Editor } from "../src/editor";
import { fileUri, openDocument, saveDocument } from "../src/files";

// mockIPC hands the invoke args over as they are; `picked` is what pick_path answers.
let calls: { cmd: string; payload: unknown }[];
let picked: string | null;

beforeEach(() => {
  calls = [];
  picked = null;
  mockIPC((cmd, payload) => {
    calls.push({ cmd, payload });
    if (cmd === "pick_path") return picked;
    if (cmd === "read_text") return "x := 1";
    return null;
  });
});

afterEach(() => {
  clearMocks();
});

/** The part of Editor files.ts uses, recording setDocument calls. */
function fakeEditor(uri: string, text: string): { editor: Editor; documents: [string, string][] } {
  const documents: [string, string][] = [];
  let current = uri;
  const editor = {
    uri: () => current,
    text: () => text,
    setDocument(next: string, nextText: string) {
      current = next;
      documents.push([next, nextText]);
    },
  } as unknown as Editor;
  return { editor, documents };
}

describe("fileUri", () => {
  it("encodes each segment, keeping the slashes", () => {
    expect(fileUri("/home/me/my doc.cas")).toBe("file:///home/me/my%20doc.cas");
    expect(fileUri("/tmp/a#b/c.cas")).toBe("file:///tmp/a%23b/c.cas");
  });
});

describe("openDocument", () => {
  it("does nothing when the pick is cancelled", async () => {
    const { editor, documents } = fakeEditor("untitled:Untitled-1", "");
    await openDocument(editor);
    expect(calls.map((c) => c.cmd)).toEqual(["pick_path"]);
    expect(calls[0]!.payload).toEqual({ kind: "open" });
    expect(documents).toEqual([]);
  });

  it("reads the picked file into the editor", async () => {
    picked = "/tmp/a b.cas";
    const { editor, documents } = fakeEditor("untitled:Untitled-1", "");
    await openDocument(editor);
    expect(calls[1]).toEqual({ cmd: "read_text", payload: { path: "/tmp/a b.cas" } });
    expect(documents).toEqual([["file:///tmp/a%20b.cas", "x := 1"]]);
  });
});

describe("saveDocument", () => {
  it("does nothing when an untitled document's pick is cancelled", async () => {
    const { editor, documents } = fakeEditor("untitled:Untitled-1", "y := 2");
    await saveDocument(editor);
    expect(calls.map((c) => c.cmd)).toEqual(["pick_path"]);
    expect(calls[0]!.payload).toEqual({ kind: "save" });
    expect(documents).toEqual([]);
  });

  it("picks for an untitled document, writes its text, then switches the URI", async () => {
    picked = "/tmp/new #1.cas";
    const { editor, documents } = fakeEditor("untitled:Untitled-1", "y := 2");
    await saveDocument(editor);
    expect(calls.map((c) => c.cmd)).toEqual(["pick_path", "write_text"]);
    expect(calls[1]!.payload).toEqual({ path: "/tmp/new #1.cas", text: "y := 2" });
    expect(documents).toEqual([["file:///tmp/new%20%231.cas", "y := 2"]]);
  });

  it("writes a file document to its path without picking", async () => {
    const { editor, documents } = fakeEditor("file:///tmp/a%20b.cas", "z := 3");
    await saveDocument(editor);
    expect(calls).toEqual([{ cmd: "write_text", payload: { path: "/tmp/a b.cas", text: "z := 3" } }]);
    expect(documents).toEqual([]);
  });
});
