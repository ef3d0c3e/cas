// Semantic colouring from cas-lsp (CAS-DOC-61 §5, CAS-DOC-62 §11). lsp-client
// 6.3.1 has no semantic tokens, so this is ours: after initialize and after each
// change it syncs, asks textDocument/semanticTokens/full, decodes the relative
// 5-tuples by the server's legend and marks each token with `cas-tok-<type>`
// and one `cas-mod-<modifier>` per modifier bit. `.cm-content` carries
// `data-cas-tokens`: "fresh" once the marks come from the current doc's tokens,
// "pending" from construction and after each change until then.

import { LSPPlugin, type LSPClientExtension } from "@codemirror/lsp-client";
import { StateEffect, type Range, type Text } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";

export interface Legend {
  tokenTypes: string[];
  tokenModifiers: string[];
}

export interface Token {
  line: number;
  char: number;
  length: number;
  type: string;
  modifiers: string[];
}

/** cas-lsp's legend (crates/cas-lsp/src/semantic_tokens.rs:18-34), declared as the client's. */
const TOKEN_TYPES = ["keyword", "number", "string", "comment", "operator", "function", "variable", "parameter", "type"];
const TOKEN_MODIFIERS = ["declaration", "readonly", "defaultLibrary"];

/** The quiet time after an edit before tokens are asked again. */
const DEBOUNCE_MS = 300;

/** Decodes the protocol's relative encoding; a type index outside the legend drops the token. */
export function decodeTokens(data: number[], legend: Legend): Token[] {
  const tokens: Token[] = [];
  let line = 0;
  let char = 0;
  for (let i = 0; i + 4 < data.length; i += 5) {
    const [deltaLine, deltaChar, length, typeIndex, bits] = data.slice(i, i + 5) as [
      number,
      number,
      number,
      number,
      number,
    ];
    line += deltaLine;
    char = deltaLine === 0 ? char + deltaChar : deltaChar;
    const type = legend.tokenTypes[typeIndex];
    if (type == null) continue;
    const modifiers = legend.tokenModifiers.filter((_, bit) => (bits & (1 << bit)) !== 0);
    tokens.push({ line, char, length, type, modifiers });
  }
  return tokens;
}

const setTokens = StateEffect.define<DecorationSet>();

function decorations(tokens: Token[], plugin: LSPPlugin, doc: Text): DecorationSet {
  const marks: Range<Decoration>[] = [];
  for (const token of tokens) {
    const from = plugin.fromPosition({ line: token.line, character: token.char }, doc);
    const to = plugin.fromPosition({ line: token.line, character: token.char + token.length }, doc);
    if (to <= from || to > doc.length) continue;
    const classes = [`cas-tok-${token.type}`, ...token.modifiers.map((m) => `cas-mod-${m}`)];
    marks.push(Decoration.mark({ class: classes.join(" ") }).range(from, to));
  }
  return Decoration.set(marks, true);
}

const semanticPlugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet = Decoration.none;
    /** The decorations come from tokens of the current doc (`data-cas-tokens`, the e2e screenshot wait). */
    fresh = false;
    private pending = -1;

    constructor(readonly view: EditorView) {
      this.schedule();
    }

    update(update: ViewUpdate): void {
      if (update.docChanged) {
        this.decorations = this.decorations.map(update.changes);
        this.fresh = false;
        this.schedule();
      }
      for (const transaction of update.transactions)
        for (const effect of transaction.effects)
          if (effect.is(setTokens)) {
            this.decorations = effect.value;
            this.fresh = true;
          }
    }

    destroy(): void {
      if (this.pending > -1) clearTimeout(this.pending);
    }

    private schedule(): void {
      if (this.pending > -1) clearTimeout(this.pending);
      this.pending = window.setTimeout(() => {
        this.pending = -1;
        void this.refresh();
      }, DEBOUNCE_MS);
    }

    private async refresh(): Promise<void> {
      const plugin = LSPPlugin.get(this.view);
      if (plugin == null) return;
      const client = plugin.client;
      await client.initializing;
      const legend = client.serverCapabilities?.semanticTokensProvider?.legend;
      if (legend == null) return;
      client.sync();
      const doc = this.view.state.doc;
      let answer: { data: number[] } | null;
      try {
        answer = await client.request<{ textDocument: { uri: string } }, { data: number[] } | null>(
          "textDocument/semanticTokens/full",
          { textDocument: { uri: plugin.uri } },
        );
      } catch (error) {
        console.error(`semanticTokens/full: ${String(error)}`);
        return;
      }
      // The doc changed meanwhile: the next debounce asks again.
      if (answer == null || this.view.state.doc !== doc) return;
      const set = decorations(decodeTokens(answer.data, legend), plugin, doc);
      this.view.dispatch({ effects: setTokens.of(set) });
    }
  },
  {
    decorations: (value) => value.decorations,
    // Read after the plugins update, so it follows `fresh` on every transaction.
    provide: (plugin) =>
      EditorView.contentAttributes.of((view) => ({
        "data-cas-tokens": view.plugin(plugin)?.fresh === true ? "fresh" : "pending",
      })),
  },
);

/** The client extension: the capability cas-lsp reads, and the plugin that colours. */
export function semanticTokens(): LSPClientExtension {
  return {
    clientCapabilities: {
      textDocument: {
        semanticTokens: {
          requests: { full: true },
          tokenTypes: TOKEN_TYPES,
          tokenModifiers: TOKEN_MODIFIERS,
          formats: ["relative"],
        },
      },
    },
    editorExtension: semanticPlugin,
  };
}
