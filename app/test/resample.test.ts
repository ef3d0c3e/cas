// The re-sample controller (CAS-DOC-62 §16, §18 layer 2): a fake clock and a fake
// cas/plot whose answers the test settles in any order.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DEBOUNCE_MS, NOTES, type ResampleRequest, type Target, createResampler } from "../src/resample";
import type { PlotResult, PlotWindow } from "../src/types";

interface Call {
  version: number;
  ids: number[];
  window: PlotWindow;
  resolve(result: PlotResult): void;
  reject(error: unknown): void;
}

const TARGET: Target = { line: 1, ids: [0], is3d: false };

function win(a: number, b: number): PlotWindow {
  return { x: [a, b], y: [-1, 1] };
}

function answer(version: number): PlotResult {
  return { version, graphics: [] };
}

/** Lets the answer's handlers (and the awaited apply) run. */
async function flush(): Promise<void> {
  for (let k = 0; k < 10; k++) await Promise.resolve();
}

function setup() {
  const calls: Call[] = [];
  const applied: number[] = [];
  const states: [string, string, number][] = [];
  const requests: ResampleRequest[] = [];
  const outs: boolean[] = [];
  const r = createResampler({
    plot: (version, ids, window) =>
      new Promise<PlotResult>((resolve, reject) => calls.push({ version, ids, window, resolve, reject })),
    setTimeout: (run, ms) => setTimeout(run, ms),
    clearTimeout: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
    apply: (_target, _result, seq) => {
      applied.push(seq);
    },
    state: (state, note, seq) => {
      states.push([state, note, seq]);
    },
    record: (request) => {
      requests.push(request);
    },
    out: (out) => {
      outs.push(out);
    },
  });
  r.run(1);
  return { r, calls, applied, states, requests, outs };
}

describe("the re-sample controller", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("sends one request after the last of many range changes", async () => {
    const { r, calls, applied, states, requests, outs } = setup();
    for (let k = 1; k <= 5; k++) {
      r.schedule(TARGET, win(0, k));
      vi.advanceTimersByTime(100);
    }
    vi.advanceTimersByTime(DEBOUNCE_MS - 101);
    expect(calls.length).toBe(0);
    expect(states[0]).toEqual(["pending", NOTES.pending, 0]);
    vi.advanceTimersByTime(1);
    expect(calls.length).toBe(1);
    expect(calls[0]).toMatchObject({ version: 1, ids: [0], window: win(0, 5) });
    expect(r.out).toBe(true);
    calls[0]!.resolve(answer(1));
    await flush();
    expect(applied).toEqual([1]);
    expect(requests).toEqual([{ seq: 1, ids: [0], window: win(0, 5), outcome: "applied" }]);
    expect(states.at(-1)).toEqual(["fresh", "", 1]);
    expect(r.out).toBe(false);
    expect(outs).toEqual([true, false]);
  });

  it("drops an answer that is not the latest sent, in either order", async () => {
    const { r, calls, applied, requests } = setup();
    r.schedule(TARGET, win(0, 1));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    r.schedule(TARGET, win(0, 2));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    r.schedule(TARGET, win(0, 3));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    expect(calls.length).toBe(3);
    // In order (the server's one queue), then an older one after the newest.
    calls[0]!.resolve(answer(1));
    await flush();
    calls[2]!.resolve(answer(1));
    await flush();
    calls[1]!.resolve(answer(1));
    await flush();
    expect(applied).toEqual([3]);
    expect(requests.map((q) => [q.seq, q.outcome])).toEqual([
      [1, "dropped"],
      [3, "applied"],
      [2, "dropped"],
    ]);
  });

  it("marks -32801 stale and sends nothing more for the statement until the next run", async () => {
    const { r, calls, states, requests } = setup();
    r.schedule(TARGET, win(0, 1));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    calls[0]!.reject({ code: -32801, message: "stale" });
    await flush();
    expect(states.at(-1)).toEqual(["stale", NOTES.stale, 1]);
    expect(requests.at(-1)?.outcome).toBe("stale");
    r.schedule(TARGET, win(0, 2));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    expect(calls.length).toBe(1);
    r.run(2);
    r.schedule(TARGET, win(0, 2));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    expect(calls.length).toBe(2);
    expect(calls[1]!.version).toBe(2);
  });

  it("marks -32800 stopped, and the next zoom sends again", async () => {
    const { r, calls, states, requests } = setup();
    r.schedule(TARGET, win(0, 1));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    r.stop();
    calls[0]!.reject({ code: -32800, message: "interrupted" });
    await flush();
    expect(states.at(-1)).toEqual(["stopped", NOTES.stopped, 1]);
    expect(requests.at(-1)?.outcome).toBe("stopped");
    r.schedule(TARGET, win(0, 2));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    expect(calls.length).toBe(2);
  });

  it("shows -32602's message as an error", async () => {
    const { r, calls, states, requests } = setup();
    r.schedule(TARGET, win(0, 1));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    calls[0]!.reject({ code: -32602, message: "`window.x` is not a range" });
    await flush();
    expect(states.at(-1)).toEqual(["error", "`window.x` is not a range", 1]);
    expect(requests.at(-1)?.outcome).toBe("error");
  });

  it("sends nothing while a run is pending", () => {
    const { r, calls } = setup();
    r.schedule(TARGET, win(0, 1));
    r.pending(true);
    vi.advanceTimersByTime(DEBOUNCE_MS);
    r.schedule(TARGET, win(0, 2));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    expect(calls.length).toBe(0);
    r.pending(false);
    r.schedule(TARGET, win(0, 3));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    expect(calls.length).toBe(1);
  });

  it("sends nothing for a 3D picture", () => {
    const { r, calls, states } = setup();
    r.schedule({ ...TARGET, is3d: true }, win(0, 1));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    expect(calls.length).toBe(0);
    expect(states).toEqual([]);
  });

  it("drops an answer for the old version after a new run", async () => {
    const { r, calls, applied, requests } = setup();
    r.schedule(TARGET, win(0, 1));
    vi.advanceTimersByTime(DEBOUNCE_MS);
    r.run(2);
    calls[0]!.resolve(answer(1));
    await flush();
    expect(applied).toEqual([]);
    expect(requests).toEqual([{ seq: 1, ids: [0], window: win(0, 1), outcome: "dropped" }]);
  });
});
