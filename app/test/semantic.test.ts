import { describe, expect, it } from "vitest";
import { decodeTokens } from "../src/semantic";

const legend = {
  tokenTypes: ["keyword", "number", "string", "comment", "operator", "function", "variable", "parameter", "type"],
  tokenModifiers: ["declaration", "readonly", "defaultLibrary"],
};

describe("decodeTokens", () => {
  it("decodes relative lines, same-line char deltas and modifier bits", () => {
    // `f(x) := 2` then, on line 2 at char 4, `sin`.
    const data = [0, 0, 1, 5, 1, 0, 2, 1, 7, 1, 0, 3, 2, 4, 0, 0, 3, 1, 1, 0, 2, 4, 3, 5, 1 | 4];
    expect(decodeTokens(data, legend)).toEqual([
      { line: 0, char: 0, length: 1, type: "function", modifiers: ["declaration"] },
      { line: 0, char: 2, length: 1, type: "parameter", modifiers: ["declaration"] },
      { line: 0, char: 5, length: 2, type: "operator", modifiers: [] },
      { line: 0, char: 8, length: 1, type: "number", modifiers: [] },
      { line: 2, char: 4, length: 3, type: "function", modifiers: ["declaration", "defaultLibrary"] },
    ]);
  });

  it("drops a token whose type is outside the legend", () => {
    expect(decodeTokens([0, 0, 1, 9, 0, 0, 2, 1, 1, 0], legend)).toEqual([
      { line: 0, char: 2, length: 1, type: "number", modifiers: [] },
    ]);
  });
});
