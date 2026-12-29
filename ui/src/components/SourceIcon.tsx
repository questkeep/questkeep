import { For, Show } from "solid-js";
import type { GameListItem } from "../bindings/GameListItem";
import { storesOf } from "../lib/copies";
import Store from "@lucide/solid/icons/store";
import { sourceInfo } from "../lib/sources";
import { store } from "../lib/store";
import { SafeSvg } from "./SafeSvg";

/**
 * The store's logo (decorative; callers provide the name as text or a title). Plugin stores hand
 * in their own SVG, so it is sanitized before it goes into the page (`SafeSvg`).
 */
const genericIcon = () => <Store class="icon" aria-hidden="true" />;

export function SourceIcon(props: { source: string }) {
  const icon = () => sourceInfo(props.source, store.providers()).icon;
  return (
    <Show when={icon()} fallback={genericIcon()}>
      {(svg) => <SafeSvg class="source-icon" svg={svg()} fallback={genericIcon()} />}
    </Show>
  );
}

/** Display name of a game's source, from the registered providers. */
export function sourceName(source: string): string {
  return sourceInfo(source, store.providers()).name;
}

/** Names of every store a game is in, in play order ("Steam, Epic Games"). */
export function storeNames(game: GameListItem): string {
  return storesOf(game).map(sourceName).join(", ");
}

/** Logos of every store a game is in, in play order (decorative; give the names as text). */
export function SourceIcons(props: { game: GameListItem }) {
  return (
    <span class="source-icons" aria-hidden="true">
      <For each={storesOf(props.game)}>{(source) => <SourceIcon source={source} />}</For>
    </span>
  );
}
