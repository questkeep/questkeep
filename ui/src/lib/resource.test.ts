import { createRoot, createSignal, flush } from "solid-js";
import { afterEach, describe, expect, it, vi } from "vitest";
import { createResource, type Resource, type ResourceActions } from "./resource";

/** A load the test finishes by hand. */
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((ok, fail) => {
    resolve = ok;
    reject = fail;
  });
  return { promise, resolve, reject };
}

const tick = async () => {
  await new Promise((resolve) => setTimeout(resolve));
  flush();
};

let dispose: (() => void) | undefined;
afterEach(() => dispose?.());

function make<S, T>(source: () => S | undefined, fetcher: (source: S) => Promise<T>) {
  let made!: [Resource<T>, ResourceActions<T>];
  createRoot((end) => {
    dispose = end;
    made = createResource(source, fetcher);
  });
  flush();
  return made;
}

describe("createResource", () => {
  it("loads, and loads again when its source changes", async () => {
    const [id, setId] = createSignal("a");
    const fetcher = vi.fn<(id: string) => Promise<string>>((value) => Promise.resolve(value + "!"));
    const [data] = make(id, fetcher);
    expect(data.loading).toBe(true);
    expect(data()).toBeUndefined();
    await tick();
    expect(data()).toBe("a!");
    expect(data.ready).toBe(true);
    setId("a");
    flush();
    expect(fetcher).toHaveBeenCalledTimes(1);
    setId("b");
    flush();
    // The old data stays until the new one is there.
    expect(data.loading).toBe(true);
    expect(data()).toBe("a!");
    await tick();
    expect(data()).toBe("b!");
  });

  it("ignores an older load that arrives late", async () => {
    const loads = { a: deferred<string>(), b: deferred<string>() };
    const [id, setId] = createSignal<"a" | "b">("a");
    const [data] = make(id, (key: "a" | "b") => loads[key].promise);
    setId("b");
    flush();
    loads.b.resolve("new");
    await tick();
    loads.a.resolve("old");
    await tick();
    expect(data()).toBe("new");
  });

  it("loads nothing without a source", async () => {
    const [id, setId] = createSignal<string | undefined>(undefined);
    const fetcher = vi.fn<(id: string) => Promise<string>>((value) => Promise.resolve(value));
    const [data] = make(id, fetcher);
    await tick();
    expect(fetcher).not.toHaveBeenCalled();
    expect(data.loading).toBe(false);
    setId("a");
    flush();
    await tick();
    expect(data()).toBe("a");
  });

  it("reports an error, throws it when read, and recovers with refetch", async () => {
    let fail = true;
    const [data, { refetch }] = make(
      () => "a",
      (key: string) => (fail ? Promise.reject(new Error("offline")) : Promise.resolve(key)),
    );
    await tick();
    expect(data.error).toEqual(new Error("offline"));
    expect(() => data()).toThrow("offline");
    fail = false;
    refetch();
    await tick();
    expect(data.error).toBeUndefined();
    expect(data()).toBe("a");
  });

  it("changes the loaded data in place, also over a running load", async () => {
    const slow = deferred<number>();
    const [data, { mutate }] = make(
      () => "a",
      () => slow.promise,
    );
    mutate((value) => (value ?? 0) + 1);
    mutate((value) => (value ?? 0) + 1);
    flush();
    expect(data()).toBe(2);
    slow.resolve(9);
    await tick();
    expect(data()).toBe(2);
  });
});
