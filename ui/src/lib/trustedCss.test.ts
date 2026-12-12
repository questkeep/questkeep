import { afterEach, describe, expect, it } from "vitest";
import { appCssForShadow, isAppStyleSheet, rootToHost } from "./trustedCss";

describe("rootToHost", () => {
  it("moves :root and html rules to the shadow host", () => {
    expect(rootToHost(":root { --a: 1 }")).toBe(":host { --a: 1 }");
    expect(rootToHost(':root,\n:root[data-scheme="dark"] { --a: 1 }')).toBe(
      ':host,\n:host([data-scheme="dark"]) { --a: 1 }',
    );
    expect(rootToHost(':root[data-theme="questkeep"][data-scheme="light"] .btn { x: y }')).toBe(
      ':host([data-theme="questkeep"][data-scheme="light"]) .btn { x: y }',
    );
    expect(rootToHost("html,\nbody { height: 100% }")).toBe(":host,\nbody { height: 100% }");
    // Other selectors and words stay.
    expect(rootToHost(".html-view { a: b } .x { content: 'html' }")).toBe(
      ".html-view { a: b } .x { content: 'html' }",
    );
  });
});

function addStyle(css: string, set?: (style: HTMLStyleElement) => void) {
  const style = document.createElement("style");
  style.textContent = css;
  set?.(style);
  document.head.append(style);
}

describe("appCssForShadow", () => {
  afterEach(() => {
    for (const node of document.head.querySelectorAll("style")) node.remove();
  });

  it("takes the app's stylesheets, not the theme's, plugins' or extensions'", () => {
    addStyle(":root { --qk-color-text: #eee; }");
    addStyle(".modal { color: var(--qk-color-text); }");
    addStyle(".modal { display: none; }", (s) => (s.id = "qk-theme"));
    addStyle(".plugin-preview { display: none; }", (s) => (s.dataset.plugin = "evil"));
    const css = appCssForShadow(document);
    expect(css).toContain(":host {");
    expect(css).toContain(".modal { color: var(--qk-color-text); }");
    expect(css).not.toContain("display: none");
  });

  it("knows which nodes are the app's", () => {
    expect(isAppStyleSheet(null)).toBe(false);
    expect(isAppStyleSheet(document.createElement("style"))).toBe(true);
    const link = document.createElement("link");
    link.dataset.plugin = "p";
    expect(isAppStyleSheet(link)).toBe(false);
  });
});
