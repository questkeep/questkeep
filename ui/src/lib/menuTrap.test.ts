import { describe, expect, it } from "vitest";
import { inTriangle, movingToward } from "./menuTrap";

describe("inTriangle", () => {
  const a = { x: 0, y: 0 };
  const b = { x: 10, y: 0 };
  const c = { x: 0, y: 10 };

  it("accepts points inside and on the edges", () => {
    expect(inTriangle({ x: 2, y: 2 }, a, b, c)).toBe(true);
    expect(inTriangle({ x: 5, y: 5 }, a, b, c)).toBe(true);
    expect(inTriangle({ x: 0, y: 0 }, a, b, c)).toBe(true);
  });

  it("rejects points outside", () => {
    expect(inTriangle({ x: 8, y: 8 }, a, b, c)).toBe(false);
    expect(inTriangle({ x: -1, y: 1 }, a, b, c)).toBe(false);
  });
});

describe("movingToward", () => {
  // A submenu to the right of the pointer, 100 to 200 wide and 0 to 300 high.
  const box = { left: 100, right: 200, top: 0, bottom: 300 } as DOMRectReadOnly;

  it("holds a move toward the submenu, also onto the item below", () => {
    expect(movingToward({ x: 60, y: 160 }, { x: 40, y: 150 }, box)).toBe(true);
  });

  it("lets go of a move straight down or away", () => {
    expect(movingToward({ x: 41, y: 400 }, { x: 40, y: 150 }, box)).toBe(false);
    expect(movingToward({ x: 10, y: 150 }, { x: 40, y: 150 }, box)).toBe(false);
  });

  it("works for a submenu on the left", () => {
    const left = { left: -200, right: -100, top: 0, bottom: 300 } as DOMRectReadOnly;
    expect(movingToward({ x: -20, y: 160 }, { x: 0, y: 150 }, left)).toBe(true);
  });
});
