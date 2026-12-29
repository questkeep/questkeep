import { type Accessor, createMemo, createSignal, type Setter } from "solid-js";
import type { Game } from "../../bindings/Game";
import type { GameListItem } from "../../bindings/GameListItem";
import type { ViewUiState } from "../../bindings/ViewUiState";
import { rangeSelection, toggleSelected } from "../selection";
import type { Page } from "./types";

export interface SelectionDeps {
  games: Accessor<GameListItem[]>;
  pinnedGame: Accessor<Game | null>;
  /** The selected game with all its data, once loaded (`game` null: it could not be loaded). */
  loadedGame: Accessor<{ id: string; game: Game | null } | null>;
  activeViewId: Accessor<string | null>;
  /** What the open view remembers (its selected game is in there). */
  activeUi: Accessor<ViewUiState>;
  updateUi: (id: string | null, change: (state: ViewUiState) => ViewUiState) => void;
  setPage: Setter<Page>;
  setDetailsOpen: Setter<boolean>;
}

/** The selected game and the multi-selection of the open view. */
export function createSelection(deps: SelectionDeps) {
  const {
    games,
    pinnedGame,
    loadedGame,
    activeViewId,
    activeUi,
    updateUi,
    setPage,
    setDetailsOpen,
  } = deps;
  /** The open view's selected game. */
  const selectedId = () => activeUi().selected;
  /** Games selected together (multi-select), in selection order; empty for one game. */
  const [multi, setMulti] = createSignal<ReadonlySet<string>>(new Set());
  /** Where a Shift range starts: the game clicked last without Shift. */
  let rangeAnchor: string | null = null;

  const indexById = createMemo(() => {
    const map = new Map<string, number>();
    games().forEach((game, index) => map.set(game.id, index));
    return map;
  });
  /** Every selected game id: the multi-selection, or the one selected game. */
  const selectedIds = createMemo<ReadonlySet<string>>(() => {
    const ids = multi();
    if (ids.size > 0) return ids;
    const id = selectedId();
    return new Set(id === null ? [] : [id]);
  });
  /** The selected games that are in the list, in selection order. */
  const selectedGames = createMemo(() =>
    [...selectedIds()].flatMap((id) => {
      const index = indexById().get(id);
      return index === undefined ? [] : [games()[index] as GameListItem];
    }),
  );
  const selectedIndex = createMemo(() => {
    const id = selectedId();
    return id === null ? -1 : (indexById().get(id) ?? -1);
  });
  /** The selected game's list entry (or the pinned game): what keys and menus act on. */
  const selectedItem = createMemo<GameListItem | undefined>(() => {
    const id = selectedId();
    if (id === null) return undefined;
    const index = indexById().get(id);
    if (index !== undefined) return games()[index];
    const pinned = pinnedGame();
    return pinned?.id === id ? pinned : undefined;
  });
  /**
   * The selected game with all its data, for the details panel. Keeps the last known game while
   * it is temporarily filtered out of the list, and the one shown before while another loads
   * (the panel stays put instead of flashing empty).
   */
  const selectedGame = createMemo<Game | undefined>((previous) => {
    const id = selectedId();
    if (id === null) return undefined;
    const known = selectedItem() !== undefined || previous?.id === id;
    if (!known) return undefined;
    const loaded = loadedGame();
    if (loaded?.id === id) return loaded.game ?? undefined;
    const pinned = pinnedGame();
    if (pinned?.id === id) return pinned;
    return previous;
  });

  /** Selects a game in a view (the open one, or the one that is about to open); remembered. */
  function setSelectedId(id: string | null, viewId = activeViewId()) {
    if (viewId === activeViewId() && selectedId() === id) return;
    updateUi(viewId, (state) => ({ ...state, selected: id }));
  }

  /** Selects one game, ending a multi-selection; `viewId` as in `setSelectedId`. */
  function selectGame(id: string | null, viewId = activeViewId()) {
    setMulti(new Set<string>());
    rangeAnchor = id;
    setSelectedId(id, viewId);
    if (id === null) setDetailsOpen(false);
  }

  function selectAndOpen(id: string) {
    setPage("library");
    setMulti(new Set<string>());
    rangeAnchor = id;
    setSelectedId(id);
    setDetailsOpen(true);
  }

  /** Ctrl+click: adds the game to the selection or takes it out. */
  function toggleSelect(id: string) {
    const next = toggleSelected(multi(), selectedId(), id);
    setMulti(next);
    rangeAnchor = id;
    setSelectedId(next.has(id) ? id : ([...next].at(-1) ?? null));
  }

  /** Shift+click and Shift+arrows: selects from the anchor to `id` in the view's order. */
  function selectRange(order: readonly string[], id: string) {
    const ids = rangeSelection(order, rangeAnchor ?? selectedId(), id);
    setMulti(new Set(ids));
    setSelectedId(id);
  }

  /** Ctrl+A: selects every game in the view. */
  function selectAll(order: readonly string[]) {
    if (order.length === 0) return;
    setMulti(new Set(order));
  }

  function clearSelection() {
    setMulti(new Set<string>());
  }

  return {
    selectedId,
    setMulti,
    setSelectedId,
    selectedIds,
    selectedGames,
    selectedItem,
    selectedGame,
    selectGame,
    /** The members `store` hands out. */
    expose: {
      selectedId,
      selectedIndex,
      selectedItem,
      selectedGame,
      // selection
      selectGame,
      toggleSelect,
      selectRange,
      selectAll,
      clearSelection,
      selectedIds,
      selectedGames,
      isSelected: (id: string) => selectedIds().has(id),
      /** Several games are selected (the multi-select panel shows). */
      isMulti: () => selectedGames().length > 1,
      selectAndOpen,
      openDetails: () => setDetailsOpen(selectedId() !== null),
      closeDetails: () => setDetailsOpen(false),
    },
  };
}
