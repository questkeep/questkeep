import { type Accessor, createMemo, createSignal } from "solid-js";
import type { ViewUiState } from "../../bindings/ViewUiState";
import * as api from "../api";
import { EXPLORE_ID } from "../views";
import { DEFAULT_VIEW_UI, createDebouncedSaver } from "../viewUi";

/** How long UI state (panel, selection, collapsed groups) waits before it is saved. */
const UI_SAVE_DELAY_MS = 500;
// Before any view is open (tests, startup) the selection lives under this key, never saved.
export const NO_VIEW = "";

export interface ViewUiDeps {
  activeViewId: Accessor<string | null>;
}

/** What each view remembers (panel, selection, collapsed groups); saved shortly after a change. */
export function createViewUi({ activeViewId }: ViewUiDeps) {
  /** What each view remembers (panel, selection, collapsed groups); Explore's is never saved. */
  const [viewUi, setViewUi] = createSignal<Readonly<Record<string, ViewUiState>>>({});
  const uiOf = (id: string | null) => viewUi()[id ?? NO_VIEW] ?? DEFAULT_VIEW_UI;
  const activeUi = createMemo(() => uiOf(activeViewId()));
  const uiSaver = createDebouncedSaver<ViewUiState>((id, state) => {
    void Promise.resolve()
      .then(() => api.setViewUiState(id, state))
      .catch(() => undefined);
  }, UI_SAVE_DELAY_MS);
  /** Writes pending UI state before the page goes away (reload, update install). */
  const flushUi = () => uiSaver.flush();

  /** Changes what a view remembers; saved shortly after (never for Explore). */
  function updateUi(id: string | null, change: (state: ViewUiState) => ViewUiState) {
    const key = id ?? NO_VIEW;
    let next: ViewUiState = DEFAULT_VIEW_UI;
    // Worked out in the setter: an earlier change of this task isn't in `uiOf` yet.
    setViewUi((current) => {
      next = change(current[key] ?? DEFAULT_VIEW_UI);
      return { ...current, [key]: next };
    });
    if (key !== EXPLORE_ID && key !== NO_VIEW) uiSaver.schedule(key, next);
  }

  /** Loads what each view remembers. Changes made before it arrived win. */
  async function loadViewUi() {
    const loaded = (await api.viewUiStates()) ?? {};
    setViewUi((current) => ({ ...loaded, ...current }));
  }

  return {
    setViewUi,
    activeUi,
    uiSaver,
    flushUi,
    updateUi,
    loadViewUi,
    /** The members `store` hands out. */
    expose: {
      /** The details panel floats over the list in the open view (grid and table). */
      panelFloating: () => activeUi().panelFloating,
      setPanelFloating: (floating: boolean) =>
        updateUi(activeViewId(), (state) => ({ ...state, panelFloating: floating })),
      /** The open view's details panel width in px; null is the theme default. */
      panelWidth: () => activeUi().panelWidth,
      setPanelWidth: (width: number) =>
        updateUi(activeViewId(), (state) => ({ ...state, panelWidth: width })),
      /** The open view's list width in the details layout in px; null is the theme default. */
      listWidth: () => activeUi().listWidth,
      setListWidth: (width: number) =>
        updateUi(activeViewId(), (state) => ({ ...state, listWidth: width })),
    },
  };
}
