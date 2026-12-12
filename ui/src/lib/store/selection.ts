import { batch, createMemo, createSignal, type Accessor, type Setter } from "solid-js";
import type { Game } from "../../bindings/Game";
import type { ViewUiState } from "../../bindings/ViewUiState";
import { rangeSelection, toggleSelected } from "../selection";
import type { Page } from "./types";

export interface SelectionDeps {
  games: Accessor<Game[]>;
  pinnedGame: Accessor<Game | null>;
  activeViewId: Accessor<string | null>;
  /** What the open view remembers (its selected game is in there). */
  activeUi: Accessor<ViewUiState>;
  updateUi: (id: string | null, change: (state: ViewUiState) => ViewUiState) => void;
  setPage: Setter<Page>;
  setDetailsOpen: Setter<boolean>;
}

/** The selected game and the multi-selection of the open view. */
export function createSelection(deps: SelectionDeps) {
  const { games, pinnedGame, activeViewId, activeUi, updateUi, setPage, setDetailsOpen } = deps;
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
      return index === undefined ? [] : [games()[index] as Game];
    }),
  );
  const selectedIndex = createMemo(() => {
    const id = selectedId();
    return id === null ? -1 : (indexById().get(id) ?? -1);
  });
  // Keeps the last known game while it is temporarily filtered out of the list.
  const selectedGame = createMemo<Game | undefined>((previous) => {
    const id = selectedId();
    if (id === null) return undefined;
    const index = indexById().get(id);
    if (index !== undefined) return games()[index];
    const pinned = pinnedGame();
    if (pinned?.id === id) return pinned;
    return previous?.id === id ? previous : undefined;
  });

  /** Selects a game in the open view (remembered per view). */
  function setSelectedId(id: string | null) {
    if (selectedId() === id) return;
    updateUi(activeViewId(), (state) => ({ ...state, selected: id }));
  }

  function selectGame(id: string | null) {
    setMulti(new Set<string>());
    rangeAnchor = id;
    setSelectedId(id);
    if (id === null) setDetailsOpen(false);
  }

  function selectAndOpen(id: string) {
    batch(() => {
      setPage("library");
      setMulti(new Set<string>());
      rangeAnchor = id;
      setSelectedId(id);
      setDetailsOpen(true);
    });
  }

  /** Ctrl+click: adds the game to the selection or takes it out. */
  function toggleSelect(id: string) {
    const next = toggleSelected(multi(), selectedId(), id);
    batch(() => {
      setMulti(next);
      rangeAnchor = id;
      setSelectedId(next.has(id) ? id : ([...next].at(-1) ?? null));
    });
  }

  /** Shift+click and Shift+arrows: selects from the anchor to `id` in the view's order. */
  function selectRange(order: readonly string[], id: string) {
    const ids = rangeSelection(order, rangeAnchor ?? selectedId(), id);
    batch(() => {
      setMulti(new Set(ids));
      setSelectedId(id);
    });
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
    selectedGame,
    selectGame,
    /** The members `store` hands out. */
    expose: {
      selectedId,
      selectedIndex,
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
