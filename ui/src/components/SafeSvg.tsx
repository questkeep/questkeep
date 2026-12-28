import { createMemo, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import { sanitizeSvg } from "../lib/safeSvg";

/**
 * SVG markup from outside the app (a plugin store's icon), sanitized (see `sanitizeSvg`) and put
 * into the page. The one component that may set `innerHTML` with such markup
 * (docs/CONVENTIONS.md, rule 10). Decorative: give the name as text next to it.
 */
export function SafeSvg(props: { svg: string; class?: string; fallback?: JSX.Element }) {
  const clean = createMemo(() => sanitizeSvg(props.svg));
  return (
    <Show when={clean()} fallback={props.fallback}>
      {(markup) => <span class={props.class} aria-hidden="true" innerHTML={markup()} />}
    </Show>
  );
}
