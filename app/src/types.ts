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

/** cas/plot's window (CAS-DOC-61 §24): `x` required with a < b, `y` optional; the app sends no `z`. */
export interface PlotWindow {
  x: Pair;
  y?: Pair;
}

/** cas/plot params: the shown run's version and the statement's kept ids (1 .. 64). */
export interface PlotParams {
  textDocument: TextDocumentIdentifier;
  version: number;
  ids: number[];
  window: PlotWindow;
}

/** cas/plot's answer: per id a graphic re-sampled to the window, or `{id, error}`. */
export interface PlotResult {
  version: number;
  graphics: Graphic[];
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
  /** The statement's graphics (CAS-DOC-63 §6); absent or null for a value. */
  graphics?: Graphic[] | null;
}

/** A graphic (crates/cas-lsp/src/graphics.rs `json`), or cas/plot's `{id, error}` (`failed`). */
export type Graphic = DrawnGraphic | FailedGraphic;

export interface DrawnGraphic {
  /** The kept graphic's id for cas/plot; null when not kept. */
  id: number | null;
  view: View;
  items: Item[];
  truncated: boolean;
}

export interface FailedGraphic {
  id: number;
  error: string;
}

export type Pair = [number, number];
export type Triple = [number, number, number];

/** An item's attributes (graphics.rs `style`). */
export interface Style {
  /** "#rrggbb". */
  color: string;
  lineWidth: number;
  line: "solid" | "dash" | "dot" | "dashdot" | "dashdotdot";
  cap: "flat" | "round" | "square" | null;
  point: "cross" | "rhombus" | "plus" | "square" | "invisible" | "triangle" | "star" | "point";
  pointWidth: number;
  fill: boolean;
  opacity: number;
  /** 1 .. 4. */
  quadrant: number;
  hidden: boolean;
}

/** Fields every item carries besides its kind's. */
interface ItemBase {
  style: Style;
  legend: string | null;
}

/** Each run a flat `x, y, x, y, …` list; a break between runs. */
export interface CurveItem extends ItemBase {
  kind: "curve";
  runs: number[][];
}
export interface PointItem extends ItemBase {
  kind: "point";
  at: Pair;
}
export interface SegmentItem extends ItemBase {
  kind: "segment" | "line" | "vector";
  from: Pair;
  to: Pair;
}
/** Flat `x, y, …`, closed implicitly. */
export interface PolygonItem extends ItemBase {
  kind: "polygon";
  points: number[];
}
export interface TextItem extends ItemBase {
  kind: "text";
  at: Pair;
  text: string;
}
/** Rectangles flat `x0, x1, y0, y1, …`; `colors[k]` for decided rectangle k. */
export interface CellsItem extends ItemBase {
  kind: "cells";
  decided: number[];
  undecided: number[];
  colors: string[] | null;
}
export interface ArcItem extends ItemBase {
  kind: "arc";
  center: Pair;
  radius: number;
  angles: Pair;
}
/**
 * `rows` by `cols` samples row-major, flat `x, y, z, …`, a null triple a missing
 * sample; `ranges` `[x0, x1, y0, y1]`; `holes` flat `i, j, …` cells left out.
 */
export interface SurfaceItem extends ItemBase {
  kind: "surface";
  ranges: [number, number, number, number];
  rows: number;
  cols: number;
  points: (number | null)[];
  holes: number[];
}
/** Each run a flat `x, y, z, …` list. */
export interface Curve3dItem extends ItemBase {
  kind: "curve3d";
  runs: number[][];
}
export interface Segment3dItem extends ItemBase {
  kind: "segment3d" | "vector3d";
  from: Triple;
  to: Triple;
}

export type Item =
  | CurveItem
  | PointItem
  | SegmentItem
  | PolygonItem
  | TextItem
  | CellsItem
  | ArcItem
  | SurfaceItem
  | Curve3dItem
  | Segment3dItem;

/** A graphic's window and settings (graphics.rs `view`). */
export interface View {
  x: Pair;
  y: Pair;
  axes: boolean;
  ortho: boolean;
  title: string | null;
  labels: [string, string] | null;
  xtick: number | null;
  ytick: number | null;
  shownames: boolean;
  axisUnit: [number | null, number | null];
  axisColor: [string | null, string | null];
  axisName: [string | null, string | null];
  z: Pair | null;
  ztick: number | null;
  zAxisUnit: number | null;
  zAxisColor: string | null;
  zAxisName: string | null;
  quaternion: [number, number, number, number] | null;
  texture: string | null;
  axesMode: number | null;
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
