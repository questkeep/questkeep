import { batch, createMemo, createSignal, type Accessor, type Setter } from "solid-js";
import type { GameListItem } from "../../bindings/GameListItem";
import type { GameQuery } from "../../bindings/GameQuery";
import type { GroupBy } from "../../bindings/GroupBy";
import type { LibraryView } from "../../bindings/LibraryView";
import type { SidebarPage } from "../../bindings/SidebarPage";
import type { SortField } from "../../bindings/SortField";
import type { ViewColumn } from "../../bindings/ViewColumn";
import type { ViewLayout } from "../../bindings/ViewLayout";
import type { ViewSection } from "../../bindings/ViewSection";
import type { ViewUiState } from "../../bindings/ViewUiState";
import * as api from "../api";
import { errorMessage } from "../errors";
import { PATCH_LIMIT, patchList } from "../listPatch";
import { defaultDescending, defaultQuery } from "../query";
import { composeSidebar, splitSidebar, validArrangement, type KnownPage } from "../sidebarPages";
import { DEFAULT_VIEW_UI } from "../viewUi";
import { takeLegacyViewMode, type ViewMode } from "../viewMode";
import {
  allViews,
  effectiveState,
  EXPLORE_ID,
  exploreView,
  findView,
  sameFilters,
  sameListing,
  sectionOrder,
  withChange,
  withoutDraft,
  type Drafts,
  type ViewState,
} from "../views";
import type { NewViewInput, Page, Toast } from "./types";

export const REFRESH_DEBOUNCE_MS = 60;
/** How long the sidebar's counts wait for changes to settle. */
export const COUNTS_DEBOUNCE_MS = 500;

export interface ViewsDeps {
  activeViewId: Accessor<string | null>;
  setActiveViewId: Setter<string | null>;
  sidebarPages: Accessor<SidebarPage[]>;
  setSidebarPages: Setter<SidebarPage[]>;
  games: Accessor<GameListItem[]>;
  setGames: Setter<GameListItem[]>;
  setViewUi: Setter<Readonly<Record<string, ViewUiState>>>;
  setPage: Setter<Page>;
  setDetailsOpen: Setter<boolean>;
  setMulti: Setter<ReadonlySet<string>>;
  setPinnedGame: (game: null) => void;
  pushToast: (kind: Toast["kind"], message: string, action?: Toast["action"]) => void;
}

/**
 * The views (sections, drafts, Explore, counts, the sidebar's arrangement) and the open view's
 * game list.
 */
export function createViews(deps: ViewsDeps) {
  const {
    activeViewId,
    setActiveViewId,
    sidebarPages,
    setSidebarPages,
    games,
    setGames,
    setViewUi,
    setPage,
    setDetailsOpen,
    setMulti,
    setPinnedGame,
    pushToast,
  } = deps;
  const [sections, setSections] = createSignal<ViewSection[]>([]);
  const [drafts, setDrafts] = createSignal<Drafts>({});
  // The keyword filter: narrows the open view by name, never saved with it.
  const [keyword, setKeyword] = createSignal<string | null>(null);
  const [viewCounts, setViewCounts] = createSignal<Readonly<Record<string, number>>>({});
  const [editingViews, setEditingViews] = createSignal(false);
  const [loading, setLoading] = createSignal(false);
  /** A view was just opened and its games are not in yet. */
  const [viewLoading, setViewLoading] = createSignal(false);
  const [seenSources, setSeenSources] = createSignal<ReadonlySet<string>>(new Set());

  // Explore's starting point; its changes are an ordinary draft on top.
  const [explore, setExplore] = createSignal<LibraryView>(exploreView());
  const activeView = createMemo(() =>
    activeViewId() === EXPLORE_ID ? explore() : findView(sections(), activeViewId()),
  );
  const viewState = createMemo<ViewState>(() => {
    const view = activeView();
    return view
      ? effectiveState(view, drafts())
      : { query: defaultQuery(), layout: "grid", group: "none", groupList: false, columns: [] };
  });
  const query = createMemo(
    (): GameQuery => ({ ...viewState().query, search: keyword() }),
    undefined,
    {
      equals: sameListing,
    },
  );
  const viewMode = createMemo<ViewMode>(() => viewState().layout);
  const groupBy = createMemo<GroupBy>(() => viewState().group);
  /** The open view lists its groups beside the games. */
  const groupList = createMemo(() => viewState().groupList && groupBy() !== "none");

  let requestSeq = 0;
  let refreshTimer: ReturnType<typeof setTimeout> | undefined;

  async function refresh(): Promise<void> {
    const seq = ++requestSeq;
    clearTimeout(changedTimer);
    changedIds.clear();
    setLoading(true);
    try {
      const list = await api.listGames(query());
      if (seq !== requestSeq) return; // a newer request superseded this one
      batch(() => {
        setGames(list);
        setSeenSources((prev) => {
          const next = new Set(prev);
          for (const game of list) next.add(game.source);
          return next.size === prev.size ? prev : next;
        });
        setLoading(false);
        setViewLoading(false);
      });
      void refreshCounts();
    } catch (error) {
      if (seq !== requestSeq) return;
      setLoading(false);
      setViewLoading(false);
      pushToast("error", errorMessage(error));
    }
  }

  function scheduleRefresh(delay = REFRESH_DEBOUNCE_MS) {
    clearTimeout(refreshTimer);
    refreshTimer = setTimeout(() => void refresh(), delay);
  }

  // Games the core reported changed, read together once the changes settle.
  const changedIds = new Set<string>();
  let changedTimer: ReturnType<typeof setTimeout> | undefined;
  /**
   * Updates the changed games `ids` in the open view: reads only those (a cover download sends
   * one game at a time) and reloads the whole view only when the batch is large or a game joins
   * the view or moves in its order. An empty `ids` (anything may have changed) reloads.
   */
  function refreshChanged(ids: readonly string[]) {
    if (ids.length === 0) {
      scheduleRefresh();
      return;
    }
    for (const id of ids) changedIds.add(id);
    clearTimeout(changedTimer);
    changedTimer = setTimeout(() => void applyChanged(), REFRESH_DEBOUNCE_MS);
  }

  async function applyChanged(): Promise<void> {
    const ids = [...changedIds];
    changedIds.clear();
    if (ids.length > PATCH_LIMIT) return refresh();
    const seq = requestSeq;
    const listed = query();
    try {
      const matching = await api.listGames(listed, ids);
      // A reload (or another view) since then has the newer list.
      if (seq !== requestSeq || !sameListing(listed, query())) return;
      const next = patchList(games(), ids, matching ?? [], listed.sort);
      if (next === null) return refresh();
      setGames(next);
      scheduleCounts();
    } catch {
      return refresh();
    }
  }

  let countsTimer: ReturnType<typeof setTimeout> | undefined;
  /** Counts the views again once changes settle (a cover download changes nothing they count). */
  function scheduleCounts() {
    clearTimeout(countsTimer);
    countsTimer = setTimeout(() => void refreshCounts(), COUNTS_DEBOUNCE_MS);
  }

  let countSeq = 0;
  /** The sidebar's game count of every view, following unsaved changes. */
  async function refreshCounts(): Promise<void> {
    const seq = ++countSeq;
    const views = allViews(sections());
    if (views.length === 0) return;
    try {
      const counts = await api.countGames(
        views.map((view) => effectiveState(view, drafts()).query),
      );
      if (seq !== countSeq) return;
      setViewCounts(Object.fromEntries(views.map((view, i) => [view.id, counts[i] ?? 0])));
    } catch {
      // Counts are a convenience; the list itself reports errors.
    }
  }

  /** Changes the open view's filters, sort or layout; kept as a draft until saved. */
  function changeView(change: (state: ViewState) => ViewState) {
    const view = activeView();
    if (!view) return;
    setDrafts((current) => withChange(current, view, change));
    scheduleRefresh(0);
  }

  function changeQuery(patch: Partial<GameQuery>) {
    changeView((state) => ({ ...state, query: { ...state.query, ...patch } }));
  }

  function selectView(id: string) {
    batch(() => {
      setPage("library");
      // Coming back from another page to the open view keeps its keyword filter.
      if (id !== activeViewId()) {
        setViewLoading(true);
        setKeyword(null);
        setDetailsOpen(false);
        setMulti(new Set<string>());
      }
      setActiveViewId(id);
      setPinnedGame(null);
    });
    scheduleRefresh(0);
  }

  /** Loads the views; keeps the open one if it still exists, else opens the first. */
  async function loadViews(): Promise<void> {
    let list = (await api.listViews()) ?? [];
    // Before views existed the layout was remembered locally; it becomes "All games"'s layout.
    const legacy = takeLegacyViewMode();
    const all = findView(list, "all");
    if (legacy !== null && all && all.layout !== legacy) {
      await api.updateView(all.id, { layout: legacy }).catch(() => undefined);
      list = await api.listViews();
    }
    batch(() => {
      setSections(list);
      const ids = new Set([...allViews(list).map((v) => v.id), EXPLORE_ID]);
      setDrafts((current) =>
        Object.fromEntries(Object.entries(current).filter(([id]) => ids.has(id))),
      );
      if (!ids.has(activeViewId() ?? "")) setActiveViewId(allViews(list)[0]?.id ?? null);
    });
  }

  /** Opens Explore fresh (nothing kept from before), optionally preset with filters. */
  function openExplore(preset: Partial<GameQuery> = {}) {
    batch(() => {
      resetExplore(preset);
      setActiveViewId(null);
      selectView(EXPLORE_ID);
    });
  }

  /** Explore with `preset` on top of the default filters, without the user's changes. */
  function resetExplore(preset: Partial<GameQuery> = {}) {
    setExplore(exploreView(preset));
    setDrafts((current) => withoutDraft(current, EXPLORE_ID));
    setViewUi((current) => ({ ...current, [EXPLORE_ID]: DEFAULT_VIEW_UI }));
  }

  /** Runs a change to the views in the core, then reloads them (also after a failure). */
  async function editViews(action: () => Promise<unknown>): Promise<boolean> {
    let ok = true;
    try {
      await action();
    } catch (error) {
      ok = false;
      pushToast("error", errorMessage(error));
    }
    try {
      await loadViews();
    } catch (error) {
      pushToast("error", errorMessage(error));
    }
    scheduleRefresh(0);
    return ok;
  }

  /** Writes the open view's unsaved changes into it. */
  async function updateActiveView() {
    const view = activeView();
    if (!view) return;
    const state = viewState();
    const ok = await editViews(() =>
      api.updateView(view.id, {
        query: state.query,
        layout: state.layout,
        group: state.group,
        groupList: state.groupList,
        columns: state.columns,
      }),
    );
    if (ok) setDrafts((current) => withoutDraft(current, view.id));
  }

  /** Saves the open view's current state as a new view and opens it; the old view goes back
   *  to what it had saved. */
  async function saveAsNewView(input: NewViewInput): Promise<boolean> {
    const from = activeView();
    const state = viewState();
    let created: string | null = null;
    const ok = await editViews(async () => {
      const view = await api.createView({
        sectionId: input.sectionId,
        name: input.name,
        icon: input.icon,
        query: state.query,
        layout: state.layout,
        group: state.group,
        groupList: state.groupList,
        columns: state.columns,
      });
      created = view.id;
    });
    if (ok && created !== null) {
      const id: string = created;
      if (from) setDrafts((current) => withoutDraft(current, from.id));
      selectView(id);
    }
    return ok;
  }

  /** Moves views and sections as shown (optimistically), then stores the order. */
  async function arrangeViews(next: ViewSection[]) {
    setSections(next);
    await editViews(() => api.arrangeViews(sectionOrder(next)));
  }

  /**
   * Stores a new arrangement of the sidebar (views, sections and pages as one list, see
   * `composeSidebar`). An arrangement the sidebar does not allow is ignored.
   */
  async function arrangeSidebar(composed: ViewSection[], known: KnownPage[]) {
    if (!validArrangement(composed)) return;
    const split = splitSidebar(composed, sidebarPages(), known);
    setSidebarPages(split.placements);
    await arrangeViews(split.sections);
    const settings = await api.getSettings();
    await api.saveSettings({ ...settings, sidebarPages: split.placements });
  }

  /** Gives a sidebar page another name; the page's own title (or an empty name) brings it back. */
  async function renamePage(key: string, name: string, known: KnownPage[]) {
    const composed = composeSidebar(sections(), known, sidebarPages());
    const { placements } = splitSidebar(composed, sidebarPages(), known);
    const own = known.find((entry) => entry.key === key)?.name;
    const custom = name.trim() === own ? null : name.trim() || null;
    const next: SidebarPage[] = [];
    for (const placement of placements) {
      next.push(
        placement.key === key
          ? { key, section: placement.section, after: placement.after, name: custom }
          : placement,
      );
    }
    setSidebarPages(next);
    const settings = await api.getSettings();
    await api.saveSettings({ ...settings, sidebarPages: next });
  }

  function setViewMode(mode: ViewLayout) {
    changeView((state) => ({ ...state, layout: mode }));
  }

  function setGroupBy(group: GroupBy) {
    changeView((state) => ({ ...state, group }));
  }

  /** Lists the open view's groups beside the games (a draft until saved, like its grouping). */
  function setGroupList(shown: boolean) {
    const view = activeView();
    if (!view) return;
    // Which games load doesn't change: no reload.
    setDrafts((current) => withChange(current, view, (state) => ({ ...state, groupList: shown })));
  }

  /** Changes the open view's table columns (a draft until saved, like its sort). */
  function changeColumns(change: (columns: readonly ViewColumn[]) => ViewColumn[]) {
    const view = activeView();
    if (!view) return;
    // Columns don't change which games show: no reload.
    setDrafts((current) =>
      withChange(current, view, (state) => ({ ...state, columns: change(state.columns) })),
    );
  }

  return {
    sections,
    setSections,
    drafts,
    setDrafts,
    setKeyword,
    setViewCounts,
    setEditingViews,
    setLoading,
    seenSources,
    setSeenSources,
    activeView,
    viewState,
    query,
    groupBy,
    groupList,
    refresh,
    scheduleRefresh,
    refreshChanged,
    /** Drops a refresh that is waiting to start. */
    cancelScheduledRefresh: () => clearTimeout(refreshTimer),
    /** Makes a refresh that is under way count for nothing when it ends. */
    supersedeRefresh: () => {
      requestSeq++;
    },
    selectView,
    loadViews,
    openExplore,
    resetExplore,
    /** The members `store` hands out. */
    expose: {
      query,
      loading,
      viewLoading,
      viewMode,
      setViewMode,
      groupBy,
      setGroupBy,
      groupList,
      setGroupList,
      /** The open view's table columns as stored (empty: the defaults). */
      columns: () => viewState().columns,
      changeColumns,
      refresh,
      scheduleRefresh,
      // views
      sections,
      activeView,
      activeViewId,
      drafts,
      hasDraft: (id: string) => id in drafts(),
      viewCounts,
      editingViews,
      setEditingViews,
      selectView,
      openExplore,
      isExplore: () => activeViewId() === EXPLORE_ID,
      /** Whether the open view filters differently from how it was saved (Explore always does). */
      filtersChanged: () => {
        const view = activeView();
        return (
          activeViewId() === EXPLORE_ID || (!!view && !sameFilters(viewState().query, view.query))
        );
      },
      loadViews,
      resetView: () => {
        const view = activeView();
        if (view) setDrafts((current) => withoutDraft(current, view.id));
        scheduleRefresh(0);
      },
      updateActiveView,
      saveAsNewView,
      arrangeViews,
      arrangeSidebar,
      renamePage,
      sidebarPages,
      renameView: (id: string, name: string) => editViews(() => api.updateView(id, { name })),
      setViewIcon: (id: string, icon: string) => editViews(() => api.updateView(id, { icon })),
      duplicateView: (id: string) => editViews(() => api.duplicateView(id)),
      deleteView: (id: string) => editViews(() => api.deleteView(id)),
      createSection: async (name: string) => {
        let id: string | null = null;
        await editViews(async () => {
          id = (await api.createViewSection(name)).id;
        });
        return id as string | null;
      },
      renameSection: (id: string, name: string) => editViews(() => api.renameViewSection(id, name)),
      deleteSection: (id: string) => editViews(() => api.deleteViewSection(id)),
      // the open view's filters, sort and layout (kept as a draft until saved)
      keyword,
      setKeyword: (value: string | null) => {
        setKeyword(value);
        scheduleRefresh(0);
      },
      setSort: (sort: SortField) => changeQuery({ sort, descending: defaultDescending(sort) }),
      setSortField: (sort: SortField) => changeQuery({ sort }),
      setDescending: (descending: boolean) => changeQuery({ descending }),
      toggleDirection: () => changeQuery({ descending: !query().descending }),
      changeQuery,
    },
  };
}
