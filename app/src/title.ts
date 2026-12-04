// The document's name in the toolbar and the window title (CAS-DOC-62 §19,
// CAS-715): `span#file` shows the path's last segment (or `Untitled-1`), the
// title reads `<name> — cas`; when the text differs from the last opened or
// saved text (Text.eq, so undoing back to it clears the mark) the label ends
// with ` •` and the title begins with `• `.

import type { Text } from "@codemirror/state";

export const UNTITLED = "Untitled-1";

export interface FileTitle {
  name: string;
  /** `span#file`'s text. */
  label: string;
  /** The window title. */
  title: string;
  dirty: boolean;
}

/** The last segment of `path`, or `Untitled-1` for none. */
export function fileName(path: string | null): string {
  if (path == null) return UNTITLED;
  return path.split("/").filter((segment) => segment !== "").pop() ?? UNTITLED;
}

/** The label and title of the document at `path` holding `doc`, last opened or saved as `saved`. */
export function fileTitle(path: string | null, doc: Text, saved: Text): FileTitle {
  const name = fileName(path);
  const dirty = !doc.eq(saved);
  return { name, label: dirty ? `${name} •` : name, title: `${dirty ? "• " : ""}${name} — cas`, dirty };
}
