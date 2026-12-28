import ExternalLink from "@lucide/solid/icons/external-link";
import Search from "@lucide/solid/icons/search";
import { createMemo, createSignal, For, onSettled, Show } from "solid-js";
import { createResource } from "../lib/resource";
import type { GameListItem } from "../bindings/GameListItem";
import { translator } from "../i18n";
import { shellApps } from "../i18n/shellApps";
import { activateGame } from "../lib/actions";
import * as api from "../lib/api";
import { defaultQuery } from "../lib/query";
import { errorMessage } from "../lib/errors";
import { store } from "../lib/store";
import { GameIcon } from "./GameIcon";
import { Popover, type PopoverAnchor } from "./Popover";
import { afterUpdate } from "../lib/afterUpdate";

const tr = translator(shellApps);

/** At most two rows of four. */
const SHOWN = 8;

/** Installed, visible apps, most used first. */
const loadApps = (_revision: number) =>
  api.listGames({ ...defaultQuery(), kind: "apps", sort: "playtime", descending: true });

// The launcher stays open behind the menu (the menu counts as inside it, see Popover).
function menu(app: GameListItem, event: MouseEvent) {
  event.preventDefault();
  store.openContextMenu(app.id, { x: event.clientX, y: event.clientY }, app);
}

/**
 * The title bar's apps launcher: find box and app icons (most used first). Click starts an app,
 * right-click opens its menu, "Show all apps" opens Explore filtered to apps.
 */
export function AppsLauncher(props: {
  anchor: PopoverAnchor;
  onClose: (returnFocus: boolean) => void;
  inside: () => (Element | undefined)[];
}) {
  // Reloads when the library changes (an app hidden from its menu disappears at once).
  const [apps] = createResource(() => store.libraryRevision(), loadApps);
  const [text, setText] = createSignal("");
  let input: HTMLInputElement | undefined;

  const shown = createMemo(() => {
    const needle = text().trim().toLocaleLowerCase();
    // A failed load shows its message below instead of the icons (reading it would throw).
    const list = apps.error ? [] : (apps() ?? []);
    const matching =
      needle === "" ? list : list.filter((a) => a.name.toLocaleLowerCase().includes(needle));
    return matching.slice(0, SHOWN);
  });

  onSettled(() => {
    afterUpdate(() => input?.focus());
  });

  function start(app: GameListItem) {
    props.onClose(false);
    void activateGame(app.id);
  }

  return (
    <Popover
      anchor={props.anchor}
      class="apps"
      role="dialog"
      label={tr("apps")}
      inside={props.inside}
      onClose={props.onClose}
    >
      <label class="picker__search">
        <Search class="icon" aria-hidden="true" />
        <input
          ref={(el) => (input = el)}
          type="text"
          value={text()}
          placeholder={tr("findApp")}
          aria-label={tr("findApp")}
          onInput={(event) => setText(event.currentTarget.value)}
          onKeyDown={(event) => {
            const first = shown()[0];
            if (event.key === "Enter" && first) {
              event.preventDefault();
              start(first);
            }
          }}
        />
      </label>
      <Show
        when={shown().length > 0}
        fallback={
          <p class="apps__empty">
            {apps.error
              ? errorMessage(apps.error)
              : apps.loading
                ? tr("loading")
                : text().trim() !== ""
                  ? tr("noMatch")
                  : tr("noApps")}
          </p>
        }
      >
        <div class="apps__grid">
          <For each={shown()}>
            {(app) => (
              <button
                type="button"
                class="apps__app"
                data-tooltip={
                  app.installed
                    ? tr("start", { name: app.name })
                    : tr("notInstalled", { name: app.name })
                }
                onClick={() => start(app)}
                onContextMenu={(event) => menu(app, event)}
              >
                <span class="apps__icon">
                  <GameIcon game={app} />
                </span>
                <span class="apps__name">{app.name}</span>
              </button>
            )}
          </For>
        </div>
      </Show>
      <div class="apps__foot">
        <span class="muted">{tr("hint")}</span>
        <button
          type="button"
          class="link-btn"
          onClick={() => {
            props.onClose(false);
            store.openExplore({ kind: "apps" });
          }}
        >
          {tr("showAll")}
          <ExternalLink class="icon" aria-hidden="true" />
        </button>
      </div>
    </Popover>
  );
}
