import { flush } from "solid-js";

/**
 * Runs `work` right after the current handler, once the page shows what the handler changed (Solid
 * applies changes at the end of the task). For focusing something that only just appeared, or for
 * looking at what the rest of the handler decided. A plain `queueMicrotask` may run before that.
 */
export function afterUpdate(work: () => void): void {
  queueMicrotask(() => {
    flush();
    work();
  });
}
