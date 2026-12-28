import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
  type Setter,
  flush,
  untrack,
} from "solid-js";
import type { Game } from "../../bindings/Game";
import type { GameListItem } from "../../bindings/GameListItem";
import type { GameQuery } from "../../bindings/GameQuery";
import type { ViewSection } from "../../bindings/ViewSection";
import * as api from "../api";
import { isPluginPage, findPage } from "../extensions/registry";
import {
  EMPTY_HISTORY,
  type NavHistory,
  type NavLocation,
  canGoBack,
  canGoForward,
  replaceCurrent,
  sameStep,
  step,
  visit,
} from "../history";
import { allViews, EXPLORE_ID, sameListing, type ViewState } from "../views";
import { optional } from "./optional";
import type { Page } from "./types";

export interface HistoryDeps {
  /** Set once the startup page was chosen; from then on the open page is remembered. */
  started: Accessor<boolean>;
  page: Accessor<Page>;
  setPage: Setter<Page>;
  activeViewId: Accessor<string | null>;
  detailsOpen: Accessor<boolean>;
  setDetailsOpen: Setter<boolean>;
  selectedId: Accessor<string | null>;
  viewState: Accessor<ViewState>;
  sections: Accessor<ViewSection[]>;
  games: Accessor<GameListItem[]>;
  setPinnedGame: Setter<Game | null>;
  setSelectedId: (id: string | null, viewId?: string | null) => void;
  selectView: (id: string) => void;
  openExplore: (preset?: Partial<GameQuery>) => void;
  scheduleRefresh: (delay?: number) => void;
  showHome: () => void;
  showStatistics: () => void;
  showActivity: () => void;
  showPluginPage: (id: `plugin:${string}`) => void;
}

/** Back/forward: where the window is, showing a location again and the steps taken. */
export function createHistory(deps: HistoryDeps) {
  const {
    started,
    page,
    setPage,
    activeViewId,
    detailsOpen,
    setDetailsOpen,
    selectedId,
    viewState,
    sections,
    games,
    setPinnedGame,
    setSelectedId,
    selectView,
    openExplore,
    scheduleRefresh,
    showHome,
    showStatistics,
    showActivity,
    showPluginPage,
  } = deps;

  /** Where the window is now (for back/forward and the start after an update). */
  function currentLocation(): NavLocation {
    const current = page();
    const viewId = activeViewId();
    const inLibrary = current === "library";
    return {
      page: current,
      viewId,
      gameId: inLibrary && detailsOpen() ? selectedId() : null,
      ...(inLibrary && viewId === EXPLORE_ID ? { explore: viewState().query } : {}),
    };
  }

  /** Shows a location: its page, its view (Explore rebuilt with its filters) and its game. */
  async function goTo(location: NavLocation): Promise<void> {
    if (location.page === "home") return showHome();
    if (location.page === "statistics") return showStatistics();
    if (location.page === "activity") return showActivity();
    if (location.page === "settings") {
      setPage("settings");
      return;
    }
    if (isPluginPage(location.page)) {
      // A page whose plugin is gone falls back to the library.
      if (findPage(location.page)) return showPluginPage(location.page);
      setPage("library");
      return;
    }
    const exists =
      location.viewId === EXPLORE_ID ||
      allViews(sections()).some((view) => view.id === location.viewId);
    const viewId = exists ? location.viewId : (allViews(sections())[0]?.id ?? null);
    const listed =
      location.gameId === null ? undefined : games().find((g) => g.id === location.gameId);
    const fetched =
      location.gameId === null || listed
        ? null
        : await optional(() => api.getGame(location.gameId ?? ""));
    const game = listed ?? fetched ?? null;
    if (viewId === EXPLORE_ID) {
      if (activeViewId() !== EXPLORE_ID || page() !== "library") openExplore(location.explore);
      else setPage("library");
    } else if (viewId !== null) selectView(viewId);
    else setPage("library");
    if (game) {
      setSelectedId(game.id, viewId);
      setDetailsOpen(true);
      if (fetched && !games().some((g) => g.id === fetched.id)) setPinnedGame(fetched);
    } else setDetailsOpen(false);
    scheduleRefresh(0);
  }

  // Back/forward: page and view changes become steps; another game or filter in the same view
  // only updates the current step. Opening a game's page from elsewhere is a step of its own.
  const [history, setHistory] = createSignal<NavHistory>(EMPTY_HISTORY);
  let travelling = false;
  let forceStep = false;
  // Only a change of what the view lists counts, not a new object (a renamed view, a column).
  const viewQuery = createMemo(() => viewState().query, { equals: sameListing });
  createEffect(
    () => {
      if (!started()) return null;
      // Every change of these counts, also one `currentLocation` doesn't show right now.
      const changes = [page(), activeViewId(), detailsOpen(), selectedId(), viewQuery()];
      return { location: untrack(currentLocation), changes };
    },
    (current) => {
      if (!current) return;
      const { location } = current;
      const now = untrack(history);
      const previous = now.entries[now.index];
      const newStep = !travelling && previous && (forceStep || !sameStep(previous, location));
      forceStep = false;
      setHistory(newStep ? visit(now, location) : replaceCurrent(now, location));
    },
  );

  async function travel(delta: -1 | 1) {
    const moved = step(history(), delta);
    if (!moved) return;
    setHistory(moved.history);
    travelling = true;
    try {
      await goTo(moved.location);
      // The effect above has to see the new location while this is still a step back or forward.
      flush();
    } finally {
      travelling = false;
    }
  }

  return {
    currentLocation,
    goTo,
    /** The next change of location becomes a step of its own, even within the same view. */
    forceNextStep: () => {
      forceStep = true;
    },
    resetHistory: () => setHistory(EMPTY_HISTORY),
    /** The members `store` hands out. */
    expose: {
      canGoBack: () => canGoBack(history()),
      canGoForward: () => canGoForward(history()),
      goBack: () => travel(-1),
      goForward: () => travel(1),
    },
  };
}
