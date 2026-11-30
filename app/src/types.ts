// The wire shapes of cas-lsp's methods (CAS-DOC-61 §17). Fields the server may
// send as JSON null are `T | null` and read with `== null`, so absent and null
// are the same (C0143).

export interface Position {
  line: number;
  character: number;
}

export interface Range {
  start: Position;
  end: Position;
}

export interface TextDocumentIdentifier {
  uri: string;
}

/** cas/run params; the app sends no `range` in 2.5. */
export interface RunParams {
  textDocument: TextDocumentIdentifier;
  range?: Range | null;
}

export interface RunResult {
  version: number | null;
  stopped: "interrupted" | null;
  statements: Statement[];
}

export type StatementStatus = "ran" | "skipped" | "interrupted" | "notRun";

export interface Statement {
  range: Range;
  status: StatementStatus;
  result: ShownResult | null;
  messages: Message[];
}

export interface ShownResult {
  input: string;
  evaluator: boolean;
  truncated: boolean;
  latex: string | null;
  mathml: string | null;
}

export interface TextEdit {
  range: Range;
  newText: string;
}

export interface Message {
  severity: 1 | 2 | 3;
  range: Range;
  message: string;
  fix: TextEdit | null;
}

export interface SymbolsResult {
  version: number | null;
  definitions: Definition[];
}

export interface Definition {
  name: string;
  kind: "value" | "rule" | "assumption";
  text: string;
  range: Range | null;
}

/** The part of the initialize result the version check reads. */
export interface InitializeResult {
  capabilities: { experimental?: { cas?: { version?: unknown } | null } | null };
  serverInfo?: { name: string; version?: string | null } | null;
}
