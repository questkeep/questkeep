/**
 * What theme CSS (of plugins and of the user) may load: only `data:` URLs, local `#id`
 * references and, for plugin themes, the plugin's own files. Anything else (`https:` images that
 * report who looks at the page, files of other plugins or of the app) is dropped before the CSS
 * reaches the page. The content security policy allows `https:` images for covers, so it does not
 * stop this on its own.
 */

/** How one reference is treated: the URL to use instead, or `null` to drop it. */
export type CssUrlMap = (reference: string) => string | null;

/** Kept as they are by every map: inline data and references to an element of the page. */
export const isInlineReference = (reference: string) => /^(data:|#)/i.test(reference.trim());

/** The map for user themes: nothing outside the CSS itself. */
export const inlineOnly: CssUrlMap = (reference) =>
  isInlineReference(reference) ? reference.trim() : null;

const HEX = /[0-9a-f]/i;
const NAME_LETTER = /^[a-z-]$/i;

/**
 * Escapes outside strings and comments that stand for a letter or a dash, written as that
 * character: `u\72l(` is the same `url(` to the browser, and the checks below look for the plain
 * spelling. Other escapes (`.md\:flex`, `\31 0`) and everything in strings and comments stay.
 */
export function unescapeNameLetters(css: string): string {
  let out = "";
  let i = 0;
  while (i < css.length) {
    const c = css[i];
    if (c === "/" && css[i + 1] === "*") {
      const end = css.indexOf("*/", i + 2);
      const stop = end < 0 ? css.length : end + 2;
      out += css.slice(i, stop);
      i = stop;
    } else if (c === '"' || c === "'") {
      let j = i + 1;
      while (j < css.length && css[j] !== c && css[j] !== "\n") j += css[j] === "\\" ? 2 : 1;
      const stop = Math.min(j + 1, css.length);
      out += css.slice(i, stop);
      i = stop;
    } else if (c === "\\" && i + 1 < css.length && css[i + 1] !== "\n") {
      let j = i + 1;
      let decoded: string;
      if (HEX.test(css.charAt(j))) {
        let hex = "";
        while (j < css.length && hex.length < 6 && HEX.test(css.charAt(j))) hex += css.charAt(j++);
        // One whitespace after a hex escape belongs to it.
        if (j < css.length && /[ \t\n\r\f]/.test(css.charAt(j))) j++;
        const code = Number.parseInt(hex, 16);
        decoded = code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : "\uFFFD";
      } else {
        decoded = css.charAt(j++);
      }
      out += NAME_LETTER.test(decoded) ? decoded : css.slice(i, j);
      i = j;
    } else {
      out += c;
      i++;
    }
  }
  return out;
}

/** A quoted CSS string at `start` (its quote): the end after the closing quote and its value. */
function readString(css: string, start: number): { end: number; value: string } | null {
  const quote = css[start];
  let value = "";
  let i = start + 1;
  while (i < css.length && css[i] !== quote) {
    if (css[i] === "\n") return null;
    if (css[i] === "\\") {
      i++;
      if (i < css.length && css[i] !== "\n") value += css[i];
      i++;
    } else value += css[i++];
  }
  return i < css.length ? { end: i + 1, value } : null;
}

/** The `url(...)` at `start` (at `url(`): where it ends and the reference in it. */
function readUrl(css: string, start: number): { end: number; reference: string } | null {
  let i = start + 4;
  while (/\s/.test(css[i] ?? "")) i++;
  let reference: string;
  if (css[i] === '"' || css[i] === "'") {
    const string = readString(css, i);
    if (!string) return null;
    reference = string.value;
    i = string.end;
    while (/\s/.test(css[i] ?? "")) i++;
  } else {
    let j = i;
    while (j < css.length && css[j] !== ")" && !/\s/.test(css.charAt(j))) {
      j += css[j] === "\\" ? 2 : 1;
    }
    reference = css.slice(i, j).replace(/\\(.)/g, "$1");
    i = j;
    while (/\s/.test(css[i] ?? "")) i++;
  }
  return css[i] === ")" ? { end: i + 1, reference } : null;
}

const quoted = (url: string) => `"${url.replace(/["\\\n]/g, (c) => (c === "\n" ? "" : `\\${c}`))}"`;

/** Functions whose quoted strings are addresses too (`image-set("a.png" 1x)`). */
const STRING_URL_FUNCTIONS = /(?:-webkit-)?image-set\(|\bimage\(|\bsrc\(/gi;

/** The `(...)` from `open` (an opening parenthesis) to its partner; strings skipped. */
function closingParen(css: string, open: number): number {
  let depth = 0;
  let i = open;
  while (i < css.length) {
    const c = css[i];
    if (c === '"' || c === "'") {
      const string = readString(css, i);
      i = string ? string.end : css.length;
      continue;
    }
    if (c === "(") depth++;
    else if (c === ")" && --depth === 0) return i;
    i++;
  }
  return css.length;
}

/**
 * `css` with every address it could load passed through `map`: `url(...)` references, the
 * strings of `image-set()`, `image()` and `src()`. Dropped ones become `none` (an image of nothing,
 * or a declaration the browser ignores); `@import` never stays. Kept ones are written as quoted
 * `url("...")`.
 */
export function mapCssUrls(css: string, map: CssUrlMap): string {
  const plain = unescapeNameLetters(css);
  // url(...): one pass from left to right, so a replacement is never looked at again.
  let out = "";
  let last = 0;
  for (const match of plain.matchAll(/url\(/gi)) {
    const start = match.index;
    if (start < last) continue;
    const parsed = readUrl(plain, start);
    if (!parsed) {
      // Not a url() the checks understand: make it an unknown function, which loads nothing.
      out += `${plain.slice(last, start)}invalid-url(`;
      last = start + 4;
      continue;
    }
    const mapped = map(parsed.reference.trim());
    out += plain.slice(last, start) + (mapped === null ? "none" : `url(${quoted(mapped)})`);
    last = parsed.end;
  }
  out += plain.slice(last);

  // Strings in functions that take addresses.
  let result = "";
  last = 0;
  for (const match of out.matchAll(STRING_URL_FUNCTIONS)) {
    const open = match.index + match[0].length - 1;
    if (open < last) continue;
    const close = closingParen(out, open);
    let args = "";
    let i = open + 1;
    let from = i;
    while (i < close) {
      if (out[i] === '"' || out[i] === "'") {
        const string = readString(out, i);
        const end = string ? string.end : close;
        const mapped = string ? map(string.value.trim()) : null;
        args += out.slice(from, i) + (mapped === null ? "none" : quoted(mapped));
        i = end;
        from = i;
      } else i++;
    }
    args += out.slice(from, close);
    result += out.slice(last, open + 1) + args;
    last = close;
  }
  result += out.slice(last);

  // `@import` loads a whole style sheet: themes are one file, so it is never kept.
  return result.replace(/@import\b/gi, "@x-dropped-import");
}
