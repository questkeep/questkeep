import { createEffect, createMemo, createSignal, onCleanup, type Accessor } from "solid-js";

/** Data loaded in the background: `undefined` until it arrives. Reading a failed one throws. */
export interface Resource<T> {
  (): T | undefined;
  /** A load runs (the first one or a later one). */
  readonly loading: boolean;
  /** The data of the current source is there: nothing loads and nothing failed. */
  readonly ready: boolean;
  /** Why the last load failed. */
  readonly error: unknown;
}

export interface ResourceActions<T> {
  /** Loads again with the same source; the old data stays until the new one is there. */
  refetch: () => void;
  /** Replaces the loaded data. */
  mutate: (change: (value: T | undefined) => T | undefined) => void;
}

type Source<S> = Accessor<S | undefined | null | false>;
type Fetcher<S, T> = (source: S, info: { value: T | undefined }) => T | Promise<T>;

interface State<T> {
  value: T | undefined;
  loading: boolean;
  error: unknown;
}

/**
 * Loads data without holding the page back. Solid 2's async memos suspend: a new source would keep
 * the whole frame (the newly selected game included) until its data is there, so the UI reads this
 * instead and shows what it has. A source of `undefined`, `null` or `false` loads nothing.
 */
export function createResource<T>(fetcher: Fetcher<true, T>): [Resource<T>, ResourceActions<T>];
export function createResource<S, T>(
  source: Source<S>,
  fetcher: Fetcher<S, T>,
): [Resource<T>, ResourceActions<T>];
export function createResource<S, T>(
  ...args: [Fetcher<S, T>] | [Source<S>, Fetcher<S, T>]
): [Resource<T>, ResourceActions<T>] {
  const source = args.length === 2 ? args[0] : () => true as S;
  const fetcher = args.length === 2 ? args[1] : args[0];
  const [state, setState] = createSignal<State<T>>(
    { value: undefined, loading: true, error: undefined },
    { ownedWrite: true },
  );
  let lastValue: T | undefined;
  let current: S | undefined | null | false;
  // Only the newest load may report back, and none after the owner is gone.
  let run = 0;

  function load() {
    const id = ++run;
    const input = current;
    if (input === undefined || input === null || input === false) {
      setState((now) => (now.loading ? { ...now, loading: false } : now));
      return;
    }
    const done = (value: T) => {
      if (id !== run) return;
      lastValue = value;
      setState({ value, loading: false, error: undefined });
    };
    const failed = (error: unknown) => {
      if (id === run) setState((now) => ({ value: now.value, loading: false, error }));
    };
    setState((now) => ({ value: now.value, loading: true, error: undefined }));
    try {
      const result = fetcher(input, { value: lastValue });
      if (result instanceof Promise) result.then(done, failed);
      else done(result);
    } catch (error) {
      failed(error);
    }
  }

  // A memo: the same source value loads nothing again (effects don't compare).
  createEffect(createMemo(source), (input) => {
    current = input;
    load();
  });
  onCleanup(() => {
    run++;
  });

  const read = () => {
    const { value, error } = state();
    if (error !== undefined) throw error;
    return value;
  };
  Object.defineProperties(read, {
    loading: { get: () => state().loading },
    ready: { get: () => !state().loading && state().error === undefined },
    error: { get: () => state().error },
  });
  return [
    read as Resource<T>,
    {
      refetch: load,
      mutate: (change) => {
        run++;
        const value = change(lastValue);
        lastValue = value;
        setState({ value, loading: false, error: undefined });
      },
    },
  ];
}
