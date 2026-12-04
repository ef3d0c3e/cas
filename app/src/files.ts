// Open and Save (CAS-DOC-62 §7): pick a path through the Rust `pick_path`
// command, then `read_text` or `write_text`; graph export (§17) picks with kind
// "svg" or "png" and writes through `write_bytes`. The only module besides
// transport.ts that calls Tauri's IPC.

import { invoke } from "@tauri-apps/api/core";
import type { Editor } from "./editor";

/** The URI of an absolute path: `file://` plus each segment encodeURIComponent'd. */
export function fileUri(path: string): string {
  return "file://" + path.split("/").map(encodeURIComponent).join("/");
}

/** The path behind a `file://` URI made by `fileUri`, or `null` for any other scheme. */
function filePath(uri: string): string | null {
  if (!uri.startsWith("file://")) return null;
  return uri.slice("file://".length).split("/").map(decodeURIComponent).join("/");
}

function pick(kind: "open" | "save"): Promise<string | null> {
  return invoke<string | null>("pick_path", { kind });
}

/**
 * Opens a picked file in the editor, closing the current document without asking.
 * Returns the path opened, `null` when the pick was cancelled.
 */
export async function openDocument(editor: Editor): Promise<string | null> {
  const path = await pick("open");
  if (path == null) return null;
  const text = await invoke<string>("read_text", { path });
  editor.setDocument(fileUri(path), text);
  return path;
}

/**
 * Saves to the document's path; an untitled document picks one first and becomes that file.
 * Returns the path written, `null` when the pick was cancelled.
 */
export async function saveDocument(editor: Editor): Promise<string | null> {
  const known = filePath(editor.uri());
  const path = known ?? (await pick("save"));
  if (path == null) return null;
  const text = editor.text();
  await invoke("write_text", { path, text });
  if (known == null) editor.setDocument(fileUri(path), text);
  return path;
}

/** The file bytes of a Plotly.toImage data URL: svg is URI-encoded text (UTF-8), png is base64. */
export function imageBytes(dataUrl: string, format: "svg" | "png"): Uint8Array {
  const body = dataUrl.slice(dataUrl.indexOf(",") + 1);
  if (format === "svg") return new TextEncoder().encode(decodeURIComponent(body));
  const binary = atob(body);
  const bytes = new Uint8Array(binary.length);
  for (let k = 0; k < binary.length; k++) bytes[k] = binary.charCodeAt(k);
  return bytes;
}

/** Saves a graph image to a picked path; false (nothing written) when the pick is cancelled. */
export async function exportImage(dataUrl: string, format: "svg" | "png", line: number): Promise<boolean> {
  const path = await invoke<string | null>("pick_path", { kind: format, name: `graph-line${line}.${format}` });
  if (path == null) return false;
  // A plain number array: Tauri's JSON IPC turns it into the command's Vec<u8>.
  await invoke("write_bytes", { path, bytes: Array.from(imageBytes(dataUrl, format)) });
  return true;
}
