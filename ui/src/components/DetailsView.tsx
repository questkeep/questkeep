import { translator } from "../i18n";
import { gameChrome } from "../i18n/gameChrome";
import { libraryList } from "../i18n/libraryList";
import { loadErrors } from "../i18n/loadErrors";
import { createEffect, Show } from "solid-js";
import { store } from "../lib/store";
import { DetailsPanel } from "./DetailsPanel";
import { GameList } from "./GameList";
import { LoadBoundary } from "./LoadError";
import { MultiSelectPanel } from "./MultiSelectPanel";
import { Splitter } from "./Splitter";

const tr = translator(gameChrome);
const trList = translator(libraryList);
const trLoad = translator(loadErrors);

/**
 * The "details" library view: a narrow, virtualized list on the left and the selected game's
 * full details page on the right, with a splitter between them (width remembered per view).
 * Something is always selected while the library has games.
 */
export function DetailsView(props: {
  listWidth: number;
  minListWidth: number;
  maxListWidth: number;
}) {
  // Nothing selected (first visit, or the selection was filtered out): show the game that took
  // the selected one's place, or the first game.
  let lastIndex = 0;
  createEffect(
    () => [store.selectedIndex(), store.games()] as const,
    ([index, games]) => {
      if (index >= 0) {
        lastIndex = index;
        return;
      }
      const next = games[Math.min(lastIndex, games.length - 1)];
      if (next) store.selectGame(next.id);
    },
  );

  return (
    <div class="dview">
      <div class="dview__list" style={{ width: `${props.listWidth}px` }}>
        <GameList compact />
      </div>
      <Splitter
        label={tr("listWidth")}
        value={props.listWidth}
        min={props.minListWidth}
        max={props.maxListWidth}
        grows="right"
        onChange={(width) => store.setListWidth(width)}
      />
      <div class="dview__page">
        <Show
          when={store.isMulti()}
          fallback={
            <Show
              // A view without games shows no game (the last one is only kept while filtered out).
              when={store.games().length > 0 || store.loading() ? store.selectedGame() : undefined}
              fallback={
                <p class="dview__empty muted">
                  {store.games().length === 0 && !store.loading()
                    ? trList("empty")
                    : tr("selectToSee")}
                </p>
              }
            >
              {(game) => (
                <LoadBoundary name={trLoad("gamePage")}>
                  <DetailsPanel game={game()} variant="page" onClose={() => store.closeDetails()} />
                </LoadBoundary>
              )}
            </Show>
          }
        >
          <MultiSelectPanel
            games={store.selectedGames()}
            variant="page"
            onClose={() => store.clearSelection()}
          />
        </Show>
      </div>
    </div>
  );
}
