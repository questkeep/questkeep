import { createEffect, onCleanup, type ParentProps } from "solid-js";
import { Portal } from "solid-js/web";
import { appCssForShadow, rootToHost } from "../lib/trustedCss";
import { DEFAULT_THEME_ID, effectiveScheme, getTheme, paramProperties } from "../lib/themes";

/** Shadow roots in the page (off in component tests, whose queries do not look inside them). */
let useShadow = import.meta.env.MODE !== "test";
/** Turns the shadow root on or off (tests). */
export function setTrustedSurfaceShadow(on: boolean) {
  useShadow = on;
}

/** Before the app's CSS: the host starts from nothing that the page around it set. */
const HOST_BASE = `:host {
  all: initial;
  display: block;
  color: var(--qk-color-text);
  font-family: var(--qk-font-family);
  font-size: var(--qk-font-size-md);
  line-height: var(--qk-line-height);
  user-select: none;
  -webkit-user-select: none;
}
`;

/** What the page's CSS may not change on the host element (inline and important). */
const HOST_STYLE: Record<string, string> = {
  display: "block",
  visibility: "visible",
  opacity: "1",
  filter: "none",
  transform: "none",
  "clip-path": "none",
  mask: "none",
  position: "static",
  height: "0",
  overflow: "visible",
  "pointer-events": "auto",
};

let appCss: string | undefined;

/**
 * Draws its children (a dialog) in a shadow root with the app's own CSS and the default theme:
 * the CSS of themes (built-in, user and plugin ones) and of extensions cannot reach inside, so
 * what a plugin asks for is shown as it is. Context (translations, the store) carries over.
 * Keys typed in it do not reach the app's shortcuts. A dialog in it finds focus through its root
 * node (`getRootNode().activeElement`), not `document.activeElement`.
 */
export function TrustedSurface(props: ParentProps) {
  if (!useShadow || typeof document.body.attachShadow !== "function") {
    return <>{props.children}</>;
  }
  const host = document.createElement("div");
  host.dataset.trustedSurface = "";
  for (const [name, value] of Object.entries(HOST_STYLE)) {
    host.style.setProperty(name, value, "important");
  }
  const shadow = host.attachShadow({ mode: "open" });
  const style = document.createElement("style");
  appCss ??= appCssForShadow(document);
  const theme = getTheme(DEFAULT_THEME_ID);
  style.textContent = HOST_BASE + appCss + rootToHost(theme?.css ?? "");
  shadow.append(style);
  host.addEventListener("keydown", (event) => event.stopPropagation());
  document.body.append(host);
  onCleanup(() => host.remove());

  createEffect(() => {
    const scheme = effectiveScheme();
    host.dataset.scheme = scheme;
    host.dataset.theme = DEFAULT_THEME_ID;
    // The default theme's parameters with their defaults; the active theme's ones are undone.
    const { vars, attrs } = theme
      ? paramProperties(theme, undefined, scheme)
      : { vars: {}, attrs: {} };
    const root = document.documentElement;
    for (const name of Array.from(root.style)) {
      if (name.startsWith("--qk-") && !(name in vars)) host.style.setProperty(name, "initial");
    }
    for (const [name, value] of Object.entries(vars)) host.style.setProperty(name, value);
    for (const [name, value] of Object.entries(attrs)) host.setAttribute(name, value);
  });

  return <Portal mount={shadow}>{props.children}</Portal>;
}
