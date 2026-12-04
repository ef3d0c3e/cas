import { history, undo } from "@codemirror/commands";
import { EditorState, Text } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import { fileName, fileTitle } from "../src/title";

describe("fileName", () => {
  it("is the path's last segment, or Untitled-1", () => {
    expect(fileName("/home/me/my doc.cas")).toBe("my doc.cas");
    expect(fileName(null)).toBe("Untitled-1");
  });
});

describe("fileTitle", () => {
  it("is clean while the text is the saved text", () => {
    expect(fileTitle(null, Text.empty, Text.empty)).toEqual({
      name: "Untitled-1",
      label: "Untitled-1",
      title: "Untitled-1 — cas",
      dirty: false,
    });
  });

  it("marks an edit, clears on save, and clears when undone back to the saved text", () => {
    const path = "/tmp/fixture.cas";
    let state = EditorState.create({ doc: "x := 1", extensions: history() });
    const saved = state.doc;
    expect(fileTitle(path, state.doc, saved).title).toBe("fixture.cas — cas");

    state = state.update({ changes: { from: 6, insert: " + 2" }, userEvent: "input.type" }).state;
    expect(fileTitle(path, state.doc, saved)).toEqual({
      name: "fixture.cas",
      label: "fixture.cas •",
      title: "• fixture.cas — cas",
      dirty: true,
    });

    // Saving makes the edited text the saved text.
    expect(fileTitle(path, state.doc, state.doc).dirty).toBe(false);

    // Undoing back to the opened text clears the mark against it.
    undo({ state, dispatch: (tr) => (state = tr.state) });
    expect(state.doc.toString()).toBe("x := 1");
    expect(fileTitle(path, state.doc, saved)).toMatchObject({ label: "fixture.cas", dirty: false });
  });
});
