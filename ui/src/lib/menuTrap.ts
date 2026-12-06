export interface Point {
  x: number;
  y: number;
}

/** How long a move toward an open submenu is waited out before another item takes over. */
export const TRAP_DELAY_MS = 300;

const side = (p: Point, a: Point, b: Point) =>
  (p.x - b.x) * (a.y - b.y) - (a.x - b.x) * (p.y - b.y);

/** Whether `p` is inside the triangle `a`, `b`, `c` (its edges count). */
export function inTriangle(p: Point, a: Point, b: Point, c: Point): boolean {
  const d1 = side(p, a, b);
  const d2 = side(p, b, c);
  const d3 = side(p, c, a);
  const negative = d1 < 0 || d2 < 0 || d3 < 0;
  const positive = d1 > 0 || d2 > 0 || d3 > 0;
  return !(negative && positive);
}

/**
 * Whether a pointer at `p` is on its way from `from` (where it last was on the item that opened
 * a submenu) to the submenu `box`: inside the triangle from `from` to the box's near edge.
 */
export function movingToward(p: Point, from: Point, box: DOMRectReadOnly): boolean {
  const x = box.left >= from.x ? box.left : box.right;
  return inTriangle(p, from, { x, y: box.top }, { x, y: box.bottom });
}
