import { createRoot } from "solid-js";
import { describe, expect, it, vi } from "vitest";
import { createPointerDrag, reorderKey, rowDropIndex } from "./pointerDrag";

function pointer(type: string, init: { button?: number; clientY?: number } = {}): PointerEvent {
  // jsdom has no PointerEvent constructor; a MouseEvent carries the same fields used here.
  const event = new MouseEvent(type, { bubbles: true, cancelable: true, ...init });
  Object.defineProperty(event, "pointerId", { value: 1 });
  return event as PointerEvent;
}

function setup() {
  const onDrop = vi.fn<(item: string, target: number) => void>();
  return createRoot((dispose) => {
    const drag = createPointerDrag<string, number>({
      target: (event) => Math.round(event.clientY / 10),
      onDrop,
    });
    return { drag, onDrop, dispose };
  });
}

const keyDown = (key: string, altKey: boolean) => new KeyboardEvent("keydown", { key, altKey });

describe("createPointerDrag", () => {
  it("drops on the last target when the button is released", () => {
    const { drag, onDrop, dispose } = setup();
    drag.start(pointer("pointerdown"), "a");
    expect(drag.dragged()).toBe("a");
    window.dispatchEvent(pointer("pointermove", { clientY: 30 }));
    expect(drag.drop()).toBe(3);
    window.dispatchEvent(pointer("pointerup"));
    expect(onDrop).toHaveBeenCalledWith("a", 3);
    expect(drag.dragged()).toBeNull();
    // Later moves do nothing.
    window.dispatchEvent(pointer("pointermove", { clientY: 50 }));
    expect(drag.drop()).toBeNull();
    dispose();
  });

  it("ends without a drop when the pointer is cancelled, and ignores other buttons", () => {
    const { drag, onDrop, dispose } = setup();
    drag.start(pointer("pointerdown", { button: 2 }), "a");
    expect(drag.dragged()).toBeNull();
    drag.start(pointer("pointerdown"), "a");
    window.dispatchEvent(pointer("pointermove", { clientY: 10 }));
    window.dispatchEvent(pointer("pointercancel"));
    window.dispatchEvent(pointer("pointerup"));
    expect(onDrop).not.toHaveBeenCalled();
    expect(drag.dragged()).toBeNull();
    dispose();
  });

  it("stops listening when its owner goes away", () => {
    const { drag, onDrop, dispose } = setup();
    drag.start(pointer("pointerdown"), "a");
    dispose();
    window.dispatchEvent(pointer("pointermove", { clientY: 10 }));
    window.dispatchEvent(pointer("pointerup"));
    expect(onDrop).not.toHaveBeenCalled();
  });
});

describe("row helpers", () => {
  it("finds the drop index from the rows' middles", () => {
    const list = document.createElement("ul");
    for (const top of [0, 20, 40]) {
      const row = document.createElement("li");
      row.dataset.row = "";
      row.getBoundingClientRect = () => ({ top, height: 20 }) as DOMRect;
      list.append(row);
    }
    expect(rowDropIndex(list, "[data-row]", 5)).toBe(0);
    expect(rowDropIndex(list, "[data-row]", 25)).toBe(1);
    expect(rowDropIndex(list, "[data-row]", 99)).toBe(3);
    expect(rowDropIndex(undefined, "[data-row]", 5)).toBeNull();
  });

  it("reads Alt+Up/Down", () => {
    expect(reorderKey(keyDown("ArrowUp", true))).toBe(-1);
    expect(reorderKey(keyDown("ArrowDown", true))).toBe(1);
    expect(reorderKey(keyDown("ArrowDown", false))).toBeNull();
    expect(reorderKey(keyDown("x", true))).toBeNull();
  });
});
