import { createEffect, createRoot, flush } from "solid-js";
import { describe, expect, it } from "vitest";
import { createLiveSignal } from "./liveSignal";

describe("createLiveSignal", () => {
  it("gives the new value right after setting it", () => {
    const [count, setCount] = createLiveSignal(1);
    setCount(2);
    expect(count()).toBe(2);
    expect(setCount((n) => n + 1)).toBe(3);
    expect(count()).toBe(3);
  });

  it("tells effects about the last value once, and not about the same one", () => {
    const [count, setCount] = createLiveSignal(1);
    const seen: number[] = [];
    const dispose = createRoot((stop) => {
      createEffect(count, (value) => {
        seen.push(value);
      });
      return stop;
    });
    flush();
    setCount(2);
    setCount(3);
    flush();
    setCount(3);
    flush();
    expect(seen).toEqual([1, 3]);
    dispose();
  });
});
