import { describe, expect, it } from "vitest";
import { exactWidth, gapOf, isLongText, rowSpace } from "./detailsLayout";

function sized(width: number, style: Partial<CSSStyleDeclaration> = {}): HTMLElement {
  const element = document.createElement("div");
  Object.assign(element.style, style);
  element.getBoundingClientRect = () => ({ width }) as DOMRect;
  document.body.append(element);
  return element;
}

describe("isLongText", () => {
  it("clamps by characters", () => {
    expect(isLongText("a".repeat(300))).toBe(false);
    expect(isLongText("a".repeat(301))).toBe(true);
  });
  it("clamps by lines", () => {
    expect(isLongText("a\nb\nc\nd\ne")).toBe(false);
    expect(isLongText("a\nb\nc\nd\ne\nf")).toBe(true);
  });
});

describe("exactWidth and gapOf", () => {
  it("reads the fractional width", () => {
    expect(exactWidth(sized(12.5))).toBe(12.5);
  });
  it("reads the column gap, 0 when unset", () => {
    expect(gapOf(sized(0, { columnGap: "8px" }))).toBe(8);
    expect(gapOf(sized(0))).toBe(0);
  });
});

function page(direction: string) {
  const head = sized(500, { flexDirection: direction, columnGap: "10px" });
  head.className = "details__head";
  const cover = sized(100);
  cover.className = "details__cover";
  const row = sized(40);
  head.append(cover, row);
  document.body.append(head);
  return row;
}

describe("rowSpace", () => {
  it("counts from the header beside the cover", () => {
    expect(rowSpace(page("row"))).toBe(390);
  });
  it("uses the row itself when the header is a column", () => {
    expect(rowSpace(page("column"))).toBe(40);
  });
  it("uses the row itself without a header", () => {
    expect(rowSpace(sized(40))).toBe(40);
  });
});
