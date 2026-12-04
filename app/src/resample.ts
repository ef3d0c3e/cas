// The graph view's re-sampling through cas/plot (CAS-DOC-62 §16): a 300 ms
// debounce after the last range change, a sequence counter, and an answer applied
// only when it is the latest sent and for the shown run's version. No Plotly here:
// graphs.ts draws, this decides when to send and what an answer means, so vitest
// drives it with a fake clock and a fake `plot`.

import type { Graphic, PlotResult, PlotWindow } from "./types";

/** After the last range change. */
export const DEBOUNCE_MS = 300;
/** The document was run or reset since, or an id is not kept. */
export const STALE = -32801;
/** Stopped by cas/interrupt. */
export const STOPPED = -32800;

export const NOTES = {
  pending: "Re-sampling…",
  stale: "Stale: run the document again to re-sample",
  stopped: "Re-sampling stopped",
};

export type Outcome = "applied" | "dropped" | "stale" | "stopped" | "error";
export type ResampleState = "pending" | "fresh" | "stale" | "stopped" | "error";

/** One cas/plot as the seam records it, once answered (§18 `requests`). */
export interface ResampleRequest {
  seq: number;
  ids: number[];
  window: PlotWindow;
  outcome: Outcome;
}

/** The statement the graph view shows. */
export interface Target {
  line: number;
  /** Its graphics' non-null ids. */
  ids: number[];
  is3d: boolean;
}

export interface ResampleDeps {
  plot(version: number, ids: number[], window: PlotWindow): Promise<PlotResult>;
  setTimeout(run: () => void, ms: number): unknown;
  clearTimeout(handle: unknown): void;
  /** Draws an answer that is the latest and for the shown run; the state turns fresh once it resolves. */
  apply(target: Target, result: PlotResult, seq: number): Promise<void> | void;
  /** The view's state, its note ("" for none) and the request's number (0 before any is sent). */
  state(state: ResampleState, note: string, seq: number): void;
  record(request: ResampleRequest): void;
  /** A cas/plot went out (true) or the last out one answered (false). */
  out(out: boolean): void;
}

export interface Resampler {
  /** A run answer is shown: its version (null: nothing is sent); stale marks clear. */
  run(version: number | null): void;
  /** A run is pending (true) or answered: nothing is sent meanwhile, a scheduled send is dropped. */
  pending(on: boolean): void;
  /** The x or y range changed: sends `window` after the debounce. */
  schedule(target: Target, window: PlotWindow): void;
  /** Back to the run's view, or the view closed: nothing is sent, out answers drop. */
  cancel(): void;
  /** Stop: the scheduled send is dropped; the out request answers -32800. */
  stop(): void;
  /** A cas/plot is out. */
  readonly out: boolean;
}

function errorCode(error: unknown): number | null {
  const code = (error as { code?: unknown } | null)?.code;
  return typeof code === "number" ? code : null;
}

/** lsp-client rejects an error answer with the raw `{code, message}`. */
function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  const message = (error as { message?: unknown } | null)?.message;
  return typeof message === "string" ? message : String(error);
}

/** The per-id errors of an answer, for the note. */
function failures(graphics: Graphic[]): string {
  return graphics
    .flatMap((g) => ("error" in g ? [`graphic ${g.id}: ${g.error}`] : []))
    .join("; ");
}

export function createResampler(deps: ResampleDeps): Resampler {
  let counter = 0;
  /** The number an answer must carry to apply; -1 after cancel. */
  let latest = -1;
  let version: number | null = null;
  let runPending = false;
  let timer: unknown = null;
  let outstanding = 0;
  /** Lines answered -32801: no send until the next run. */
  const stale = new Set<number>();

  function clearTimer(): void {
    if (timer == null) return;
    deps.clearTimeout(timer);
    timer = null;
  }

  function settle(): void {
    outstanding -= 1;
    if (outstanding === 0) deps.out(false);
  }

  function send(target: Target, window: PlotWindow): void {
    timer = null;
    if (runPending || version == null || stale.has(target.line)) return;
    const seq = ++counter;
    latest = seq;
    const sentFor = version;
    const ids = [...target.ids];
    const current = (): boolean => seq === latest && sentFor === version;
    outstanding += 1;
    if (outstanding === 1) deps.out(true);
    deps.plot(sentFor, ids, window).then(
      async (result) => {
        settle();
        if (!current()) {
          deps.record({ seq, ids, window, outcome: "dropped" });
          return;
        }
        try {
          await deps.apply(target, result, seq);
        } catch (error) {
          deps.record({ seq, ids, window, outcome: "error" });
          if (current()) deps.state("error", `Drawing failed: ${errorMessage(error)}`, seq);
          return;
        }
        deps.record({ seq, ids, window, outcome: "applied" });
        if (current()) deps.state("fresh", failures(result.graphics), seq);
      },
      (error: unknown) => {
        settle();
        if (!current()) {
          deps.record({ seq, ids, window, outcome: "dropped" });
          return;
        }
        const code = errorCode(error);
        if (code === STALE) {
          stale.add(target.line);
          deps.record({ seq, ids, window, outcome: "stale" });
          deps.state("stale", NOTES.stale, seq);
        } else if (code === STOPPED) {
          deps.record({ seq, ids, window, outcome: "stopped" });
          deps.state("stopped", NOTES.stopped, seq);
        } else {
          deps.record({ seq, ids, window, outcome: "error" });
          deps.state("error", errorMessage(error), seq);
        }
      },
    );
  }

  return {
    run(v) {
      clearTimer();
      version = v;
      stale.clear();
    },
    pending(on) {
      runPending = on;
      if (on) clearTimer();
    },
    schedule(target, window) {
      if (target.is3d || target.ids.length === 0 || runPending || version == null || stale.has(target.line)) return;
      clearTimer();
      timer = deps.setTimeout(() => send(target, window), DEBOUNCE_MS);
      deps.state("pending", NOTES.pending, counter);
    },
    cancel() {
      clearTimer();
      latest = -1;
    },
    stop() {
      clearTimer();
    },
    get out() {
      return outstanding > 0;
    },
  };
}
