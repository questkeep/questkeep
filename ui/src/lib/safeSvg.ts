import DOMPurify from "dompurify";

/**
 * SVG markup from outside the app (store icons of plugins) made safe to put into the page.
 *
 * DOMPurify's SVG profile drops scripts and event handlers. On top of that nothing may restyle
 * the app (`<style>`, `style=""`), load anything (`<image>`, a `<use>` or link to another file,
 * `url(...)` that is not a local `#id`), embed other content (`<foreignObject>`, `<iframe>`) or
 * navigate (`<a>`). `currentColor` keeps working, so icons follow the theme. The Rust side
 * (`sanitize_icon`) filters the markup first; this is the second, thorough pass.
 */

// An instance of its own: hooks added here must not change how other markup is sanitized.
const purifier = DOMPurify(window);

/** Attributes whose value is an address: only a local `#id` may stay. */
const URL_ATTRIBUTES = new Set(["href", "xlink:href", "src", "xml:base", "action", "formaction"]);
/** `url(` that does not point at a local `#id`. */
const FOREIGN_URL = /url\s*\(\s*(?!['"]?\s*#)/i;

purifier.addHook("uponSanitizeAttribute", (_node, data) => {
  const name = data.attrName.toLowerCase();
  const value = data.attrValue.trim();
  if (URL_ATTRIBUTES.has(name) && !value.startsWith("#")) data.keepAttr = false;
  else if (FOREIGN_URL.test(value)) data.keepAttr = false;
});

const FORBID_TAGS = [
  "style",
  "image",
  "foreignObject",
  "foreignobject",
  "iframe",
  "a",
  "script",
  "animate",
  "animateMotion",
  "animateTransform",
  "animateColor",
  "set",
  "feImage",
  "feimage",
];

/** Sanitized results by input: the same few store icons are drawn many times (grid tiles). */
const cache = new Map<string, string | null>();
const CACHE_LIMIT = 256;

/** `svg` as markup that is safe to insert, or `null` when nothing usable (no `<svg>`) is left. */
export function sanitizeSvg(svg: string): string | null {
  const known = cache.get(svg);
  if (known !== undefined) return known;
  const clean = purifier
    .sanitize(svg, {
      USE_PROFILES: { svg: true, svgFilters: true },
      // `<use>` of an own `#id` (the hook drops any other address, so the element is inert).
      ADD_TAGS: ["use"],
      FORBID_TAGS,
      FORBID_ATTR: ["style"],
    })
    .trim();
  const result = /^<svg[\s>]/i.test(clean) ? clean : null;
  if (cache.size >= CACHE_LIMIT) cache.clear();
  cache.set(svg, result);
  return result;
}
