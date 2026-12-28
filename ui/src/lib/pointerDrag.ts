import { type Accessor, onCleanup } from "solid-js";
import { createLiveSignal } from "./liveSignal";
import { dropIndexAt } from "./categoryOrder";

/** A drag of a row by its grip handle: what is dragged and where it would land. */
export interface PointerDrag<T, D> {
  dragged: Accessor<T | null>;
  drop: Accessor<D | null>;
  /** Starts a drag from the handle's `pointerdown` (primary button only). */
  start: (event: PointerEvent, item: T) => void;
}

/**
 * Drag to reorder: `target` turns the pointer into a drop target (or none) while the pointer
 * moves, and `onDrop` gets the last one when the button is released. The handle captures the
 * pointer, and a cancelled pointer (touch scroll, focus loss) ends the drag without a drop.
 * Listeners go away with the owner.
 */
export function createPointerDrag<T, D>(options: {
  target: (event: PointerEvent, item: T) => D | null;
  onDrop: (item: T, target: D) => void;
}): PointerDrag<T, D> {
  const [dragged, setDragged] = createLiveSignal<T | null>(null);
  const [drop, setDrop] = createLiveSignal<D | null>(null);

  function stop() {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    window.removeEventListener("pointercancel", onCancel);
  }

  function onMove(event: PointerEvent) {
    const item = dragged();
    if (item !== null) setDrop(() => options.target(event, item));
  }

  function onUp() {
    stop();
    const item = dragged();
    const target = drop();
    setDragged(null);
    setDrop(null);
    if (item !== null && target !== null) options.onDrop(item, target);
  }

  function onCancel() {
    stop();
    setDragged(null);
    setDrop(null);
  }

  function start(event: PointerEvent, item: T) {
    if (event.button !== 0) return;
    event.preventDefault();
    stop();
    if (event.currentTarget instanceof Element) {
      try {
        event.currentTarget.setPointerCapture(event.pointerId);
      } catch {
        // Not an active pointer (synthetic events): the window listeners still follow it.
      }
    }
    setDragged(() => item);
    setDrop(null);
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onCancel);
  }

  onCleanup(stop);
  return { dragged, drop, start };
}

/** The drop index among the rows matching `selector` in `list`, for a pointer at `y`. */
export function rowDropIndex(
  list: Element | undefined,
  selector: string,
  y: number,
): number | null {
  if (!list) return null;
  const middles = [...list.querySelectorAll<HTMLElement>(selector)].map((row) => {
    const rect = row.getBoundingClientRect();
    return rect.top + rect.height / 2;
  });
  return dropIndexAt(middles, y);
}

/** Alt+Up/Down on a row: the direction to move it, or `null` for any other key. */
export function reorderKey(event: KeyboardEvent): -1 | 1 | null {
  if (!event.altKey || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) return null;
  return event.key === "ArrowUp" ? -1 : 1;
}
