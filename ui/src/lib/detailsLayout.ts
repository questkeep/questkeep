/** Layout math of a game's page: description clamping and the action row's available width. */

const DESCRIPTION_CLAMP_CHARS = 300;
const DESCRIPTION_CLAMP_LINES = 5;

/** Whether a description is long enough to be clamped until "Show more". */
export function isLongText(text: string): boolean {
  return text.length > DESCRIPTION_CLAMP_CHARS || text.split("\n").length > DESCRIPTION_CLAMP_LINES;
}

/**
 * Layout widths are fractional; whole-pixel ones (offsetWidth) add up to less than the browser
 * lays out, which let the row wrap for a frame before the buttons folded.
 */
export function exactWidth(element: Element): number {
  return element.getBoundingClientRect().width;
}

/** The column gap of a flex container, in pixels. */
export function gapOf(element: Element): number {
  return Number.parseFloat(getComputedStyle(element).columnGap) || 0;
}

/** Spare pixels per item, so the buttons fold just before the browser would wrap them. */
export const FIT_SLACK = 1;

/**
 * The width the action row may take. Beside the cover the row is only as wide as its content,
 * so its own width would never grow back once the buttons are folded: count from the header.
 */
export function rowSpace(row: HTMLElement): number {
  const head = row.closest<HTMLElement>(".details__head");
  const cover = head?.querySelector<HTMLElement>(".details__cover");
  if (!head || !cover) return exactWidth(row);
  const style = getComputedStyle(head);
  if (style.flexDirection !== "row") return exactWidth(row);
  const gap = Number.parseFloat(style.columnGap) || 0;
  return exactWidth(head) - exactWidth(cover) - gap;
}
