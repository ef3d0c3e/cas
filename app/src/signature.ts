// The signature tooltip (CAS-DOC-62 §19, CAS-716), in place of lsp-client
// 6.3.1's signatureHelp(), which fixes its tooltip above the line and marks the
// parameter only in bold. Typing one of the server's trigger characters (`(`,
// `,`) asks textDocument/signatureHelp; while the tooltip is open every edit or
// cursor move asks again, and a null or empty answer, Escape or leaving the
// editor closes it. The tooltip sits below the cursor line (`above: false`) and
// wraps the active parameter in `span.cas-sig-active`; lsp-client's classes
// `.cm-lsp-signature-tooltip .cm-lsp-signature` stay.

import { LSPPlugin } from "@codemirror/lsp-client";
import { type Extension, Prec, StateEffect, StateField } from "@codemirror/state";
import { EditorView, type Tooltip, ViewPlugin, type ViewUpdate, keymap, showTooltip } from "@codemirror/view";

/** The parts of LSP's SignatureHelp the tooltip reads. */
export interface SignatureHelp {
  signatures: {
    label: string;
    documentation?: string | { kind: string; value: string };
    parameters?: { label: string | [number, number] }[];
    activeParameter?: number | null;
  }[];
  activeSignature?: number | null;
  activeParameter?: number | null;
}

type Documentation = NonNullable<SignatureHelp["signatures"][number]["documentation"]>;
type MarkupContent = Parameters<LSPPlugin["docToHTML"]>[0];

/**
 * The tooltip's DOM for `help`'s active signature: its label with the active
 * parameter (by label offsets, or by its label string) in `span.cas-sig-active`,
 * then its documentation through `docToHTML` when given.
 */
export function signatureDom(help: SignatureHelp, docToHTML?: (doc: Documentation) => string): HTMLElement {
  const dom = document.createElement("div");
  dom.className = "cm-lsp-signature-tooltip";
  const signature = help.signatures[help.activeSignature ?? 0] ?? help.signatures[0]!;
  const sig = dom.appendChild(document.createElement("div"));
  sig.className = "cm-lsp-signature";
  const n = signature.activeParameter ?? help.activeParameter;
  const param = n != null ? signature.parameters?.[n] : undefined;
  let [from, to] = [0, 0];
  if (Array.isArray(param?.label)) [from, to] = param.label;
  else if (param != null) {
    const found = signature.label.indexOf(param.label);
    if (found > -1) [from, to] = [found, found + param.label.length];
  }
  if (to > from) {
    const active = document.createElement("span");
    active.className = "cas-sig-active";
    active.textContent = signature.label.slice(from, to);
    sig.append(signature.label.slice(0, from), active, signature.label.slice(to));
  } else {
    sig.textContent = signature.label;
  }
  if (signature.documentation != null && docToHTML != null) {
    const docs = dom.appendChild(document.createElement("div"));
    docs.className = "cm-lsp-signature-documentation cm-lsp-documentation";
    docs.innerHTML = docToHTML(signature.documentation);
  }
  return dom;
}

interface Open {
  help: SignatureHelp;
  tooltip: Tooltip;
}

/** Opens (with the answer and the position it was asked at) or, with `null`, closes the tooltip. */
const setSignature = StateEffect.define<{ help: SignatureHelp; pos: number } | null>();

const signatureField = StateField.define<Open | null>({
  create: () => null,
  update(open, tr) {
    for (const e of tr.effects) {
      if (!e.is(setSignature)) continue;
      if (e.value == null) return null;
      const { help } = e.value;
      // An open tooltip stays where it opened.
      const pos = open?.tooltip.pos ?? e.value.pos;
      return {
        help,
        tooltip: {
          pos,
          above: false,
          create: (view) => ({
            dom: signatureDom(help, (doc) => LSPPlugin.get(view)?.docToHTML(doc as MarkupContent) ?? ""),
          }),
        },
      };
    }
    if (open != null && tr.docChanged) {
      return { ...open, tooltip: { ...open.tooltip, pos: tr.changes.mapPos(open.tooltip.pos) } };
    }
    return open;
  },
  provide: (f) => showTooltip.from(f, (open) => open?.tooltip ?? null),
});

const signaturePlugin = ViewPlugin.fromClass(
  class {
    /** Bumped per request, so only the latest answer is shown. */
    asked = 0;
    view: EditorView;

    constructor(view: EditorView) {
      this.view = view;
    }

    update(update: ViewUpdate): void {
      const open = update.state.field(signatureField) != null;
      if (open && update.focusChanged && !update.view.hasFocus) {
        this.close();
        return;
      }
      const plugin = LSPPlugin.get(update.view);
      if (plugin == null) return;
      const triggers: string[] = plugin.client.serverCapabilities?.signatureHelpProvider?.triggerCharacters ?? [];
      let triggered = false;
      if (update.docChanged && update.transactions.some((tr) => tr.isUserEvent("input.type"))) {
        update.changes.iterChanges((_fa, _ta, _fb, _tb, inserted) => {
          const text = inserted.toString();
          if (triggers.some((ch) => text.includes(ch))) triggered = true;
        });
      }
      if (triggered || (open && (update.docChanged || update.selectionSet))) this.ask(plugin);
    }

    ask(plugin: LSPPlugin): void {
      const asked = ++this.asked;
      const pos = this.view.state.selection.main.head;
      // client.request does not sync (C0152).
      plugin.client.sync();
      plugin.client
        .request<object, SignatureHelp | null>("textDocument/signatureHelp", {
          textDocument: { uri: plugin.uri },
          position: plugin.toPosition(pos),
        })
        .then(
          (help) => {
            if (asked !== this.asked) return;
            if (help != null && help.signatures.length > 0) {
              this.view.dispatch({ effects: setSignature.of({ help, pos }) });
            } else this.close();
          },
          () => {
            if (asked === this.asked) this.close();
          },
        );
    }

    close(): void {
      this.asked++;
      // Dispatched later: a plugin's update may not dispatch.
      queueMicrotask(() => {
        if (this.view.state.field(signatureField, false) != null) this.view.dispatch({ effects: setSignature.of(null) });
      });
    }

    destroy(): void {
      this.asked++;
    }
  },
);

/** Escape closes an open tooltip, and lets other Escape bindings (an open completion) run too. */
const closeKey = Prec.high(
  keymap.of([
    {
      key: "Escape",
      run(view) {
        if (view.state.field(signatureField, false) == null) return false;
        view.dispatch({ effects: setSignature.of(null) });
        return false;
      },
    },
  ]),
);

/** The signature tooltip; goes in the LSP client's extensions in place of lsp-client's signatureHelp(). */
export function signatureTooltip(): Extension {
  return [signatureField, signaturePlugin, closeKey];
}
