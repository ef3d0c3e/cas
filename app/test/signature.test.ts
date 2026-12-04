import { describe, expect, it } from "vitest";
import { type SignatureHelp, signatureDom } from "../src/signature";

const active = (dom: HTMLElement): string | null | undefined =>
  dom.querySelector(".cm-lsp-signature .cas-sig-active")?.textContent;

describe("signatureDom", () => {
  it("marks the active parameter by its label offsets", () => {
    const help: SignatureHelp = {
      signatures: [{ label: "h(a, b)", parameters: [{ label: [2, 3] }, { label: [5, 6] }] }],
      activeSignature: 0,
      activeParameter: 1,
    };
    const dom = signatureDom(help);
    expect(dom.className).toBe("cm-lsp-signature-tooltip");
    expect(dom.querySelector(".cm-lsp-signature")?.textContent).toBe("h(a, b)");
    expect(active(dom)).toBe("b");
  });

  it("prefers the signature's own active parameter, and finds a string label", () => {
    const help: SignatureHelp = {
      signatures: [{ label: "f(x)", parameters: [{ label: "x" }], activeParameter: 0 }],
      activeParameter: 3,
    };
    expect(active(signatureDom(help))).toBe("x");
  });

  it("marks nothing past the last parameter", () => {
    const help: SignatureHelp = {
      signatures: [{ label: "f(x)", parameters: [{ label: [2, 3] }] }],
      activeParameter: 1,
    };
    const dom = signatureDom(help);
    expect(active(dom)).toBeUndefined();
    expect(dom.textContent).toBe("f(x)");
  });
});
