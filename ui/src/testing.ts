import * as library from "@solidjs/testing-library";
import { flush } from "solid-js";

export { cleanup, screen, waitFor, within } from "@solidjs/testing-library";

/**
 * Solid applies changes at the end of the current task, and `fireEvent` doesn't wait for that.
 * These two do, so a test sees the page as the user does once the event is handled. After calling
 * the store (or anything else that changes state) directly, a test calls `flush()` itself.
 */
export const render: typeof library.render = (ui, options) => {
  const result = library.render(ui, options);
  flush();
  return result;
};

type Fire = (...args: unknown[]) => unknown;
const flushing =
  (fire: Fire): Fire =>
  (...args) => {
    const result = fire(...args);
    flush();
    return result;
  };

export const fireEvent = new Proxy(library.fireEvent, {
  apply: (target, _self, args) => flushing(target as Fire)(...args),
  get: (target, name) => flushing(Reflect.get(target, name) as Fire),
});

/** What a component asked for when it appeared has arrived (the mocked API answers at once). */
export async function settled(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve));
  flush();
}
