/**
 * The CSS of a trusted surface (see components/TrustedSurface): the app's own stylesheets and the
 * default theme, moved from `:root` to the shadow host, so the install and update dialogs of
 * plugins look like the app's dialogs whatever theme is active. Theme CSS (the active theme's
 * `<style id="qk-theme">`, plugin and extension styles) is left out: a theme cannot hide or
 * restyle what a plugin asks for.
 */

/** `:root`, `:root[a][b]` and `html` as selectors of the shadow host: `:host`, `:host([a][b])`. */
export function rootToHost(css: string): string {
  return css
    .replace(/:root((?:\[[^\]]*\])*)/g, (_match, attrs: string) =>
      attrs === "" ? ":host" : `:host(${attrs})`,
    )
    .replace(/(^|[\s,{}])html(?=[\s,{[.:>~+])/g, "$1:host");
}

/** Whether a stylesheet of the page is the app's own (not a theme's, plugin's or extension's). */
export function isAppStyleSheet(node: Element | ProcessingInstruction | null): boolean {
  if (!(node instanceof HTMLStyleElement || node instanceof HTMLLinkElement)) return false;
  if (node.id === "qk-theme") return false;
  if (node.dataset.plugin !== undefined) return false;
  return true;
}

/** The text of a stylesheet's rules; empty when the browser does not let the page read them. */
function sheetText(sheet: CSSStyleSheet): string {
  try {
    return Array.from(sheet.cssRules, (rule) => rule.cssText).join("\n");
  } catch {
    return "";
  }
}

/** The app's own CSS as it is loaded in `doc`, for a shadow root. */
export function appCssForShadow(doc: Document): string {
  return rootToHost(
    Array.from(doc.styleSheets)
      .filter((sheet) => isAppStyleSheet(sheet.ownerNode as Element | null))
      .map(sheetText)
      .join("\n"),
  );
}
