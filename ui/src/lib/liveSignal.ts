import { type Accessor, createSignal, type Setter } from "solid-js";

/**
 * A signal whose value can be read right after setting it. Solid applies writes at the end of the
 * current task, so a plain signal still gives the old value until then. For state that code (not
 * only the page) works with step by step, or that plugins read back through the extension API.
 * What is computed from it (a memo) and the page still follow at the end of the task.
 */
export function createLiveSignal<T>(initial: T): [Accessor<T>, Setter<T>] {
  let value = initial;
  // Plugins and stores may set it while a component or effect runs.
  const [track, trigger] = createSignal<{ value: T }>(
    { value: initial },
    { equals: (a, b) => Object.is(a.value, b.value), ownedWrite: true },
  );
  const read = () => {
    track();
    return value;
  };
  const write = (next: unknown) => {
    value = typeof next === "function" ? (next as (previous: T) => T)(value) : (next as T);
    trigger({ value });
    return value;
  };
  return [read, write as Setter<T>];
}
