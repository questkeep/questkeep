import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  batch,
  createEffect,
  createMemo,
  createRoot,
  createSignal,
  on,
  onCleanup,
  untrack,
} from "solid-js";
import { createStore } from "solid-js/store";
import type { AccountWarning } from "../bindings/AccountWarning";
import type { SidebarPage } from "../bindings/SidebarPage";
import { setLanguage, translator } from "../i18n";
import { shellCommon } from "../i18n/shellCommon";
import { applyAppearance } from "./themes";
import { loadUserThemes } from "./userThemeStore";
import type { AppInfo } from "../bindings/AppInfo";
import type { Category } from "../bindings/Category";
import type { CompletionSettings } from "../bindings/CompletionSettings";
import type { CoreEvent } from "../bindings/CoreEvent";
import type { Game } from "../bindings/Game";
import type { GameListItem } from "../bindings/GameListItem";
import type { GameQuery } from "../bindings/GameQuery";
import type { GroupBy } from "../bindings/GroupBy";
import type { ListField } from "../bindings/ListField";
import type { PluginInfo } from "../bindings/PluginInfo";
import type { PluginUpdate } from "../bindings/PluginUpdate";
import type { ProviderInfo } from "../bindings/ProviderInfo";
import type { Settings } from "../bindings/Settings";
import type { StartPageSettings } from "../bindings/StartPageSettings";
import type { PriceSite } from "../bindings/PriceSite";
import type { SetupState } from "../bindings/SetupState";
import type { StartPage } from "../bindings/StartPage";
import type { SyncTimes } from "../bindings/SyncTimes";
import type { StartupPage } from "../bindings/StartupPage";
import type { ValueCount } from "../bindings/ValueCount";
import type { PopoverAnchor } from "../components/Popover";
import * as api from "./api";
import { errorMessage } from "./errors";
import { isFullGame } from "./gameData";
import { findPage, isPluginPage, resetRegistry } from "./extensions/registry";
import { allViews, EXPLORE_ID, viewForGame } from "./views";
import { backupLabel, IDLE_WORK, workLabel, type BackgroundWork } from "./backgroundWork";
import {
  createSyncTracker,
  IDLE_SYNC,
  isSyncBusy,
  syncResultText,
  type SyncState,
} from "./syncStatus";
import { type ViewMode } from "./viewMode";
import { HOME_PAGE, startupTarget } from "./startPage";
import { siteIconUrl, siteIconUrls } from "./siteIcons";
import { activity } from "../i18n/activity";
import { actorLabel } from "./activity";
import type { Actor } from "../bindings/Actor";
import { formatClockTime } from "./format";
import { parseLocation } from "./history";
import { createEvents } from "./store/events";
import { createGroups } from "./store/groups";
import { createHistory } from "./store/history";
import { createNotifications } from "./store/notifications";
import { optional } from "./store/optional";
import { createSelection } from "./store/selection";
import { createViewUi } from "./store/viewUi";
import { createViews, REFRESH_DEBOUNCE_MS } from "./store/views";
import type { ActivityRequest, NewViewInput, Page, Toast } from "./store/types";

const tr = translator(shellCommon);
const trActivity = translator(activity);

export type { ActivityRequest, NewViewInput, Page, Toast };

/** The Activity page without a filter. */
const blankActivity = (): Omit<ActivityRequest, "seq"> => ({
  tab: "library",
  library: {},
  system: {},
});

function createAppStore() {
  const notifications = createNotifications();
  const { pushToast, showToast, loadNotifications, checkOpenNotifications } = notifications;
  const [activeViewId, setActiveViewId] = createSignal<string | null>(null);
  const [syncTimes, setSyncTimes] = createSignal<SyncTimes>({ all: null, providers: {} });
  const [launchers, setLaunchers] = createSignal<string[]>([]);
  const [categories, setCategories] = createSignal<Category[]>([]);
  const [completion, setCompletion] = createSignal<CompletionSettings>({
    statuses: [],
    newGame: null,
    firstStart: null,
  });
  // Values of list fields with game counts, loaded when a filter needs them.
  const [valueLists, setValueLists] = createSignal<Partial<Record<ListField, ValueCount[]>>>({});
  // A game opened from the command bar that no view contains; its details show anyway.
  const [pinnedGame, setPinnedGame] = createSignal<Game | null>(null);
  /** The open game context menu, if any. */
  const [contextMenu, setContextMenu] = createSignal<{
    id: string;
    anchor: PopoverAnchor;
    returnTo: Element | null;
    /** The game itself, for one that isn't in the open view (the apps launcher). */
    game?: GameListItem;
  } | null>(null);
  /** Games on the combine screen, if it is open. */
  const [combining, setCombining] = createSignal<readonly string[] | null>(null);
  /** The open view's games as list entries (without the long fields the details panel loads). */
  const [games, setGames] = createSignal<GameListItem[]>([]);
  /** The selected game with all its data, once loaded (`game` null: it could not be loaded). */
  const [loadedGame, setLoadedGame] = createSignal<{ id: string; game: Game | null } | null>(null);
  const [detailsOpen, setDetailsOpen] = createSignal(false);
  const [running, setRunning] = createSignal<ReadonlySet<string>>(new Set());
  const [providers, setProviders] = createSignal<ProviderInfo[]>([]);
  const [plugins, setPlugins] = createSignal<PluginInfo[]>([]);
  /** Installed registry plugins with a newer version (from the last registry fetch). */
  const [pluginUpdates, setPluginUpdates] = createSignal<PluginUpdate[]>([]);
  /** The Plugin updates dialog is open (the bell entry, the Updates button in Settings > Plugins). */
  const [pluginUpdatesOpen, setPluginUpdatesOpen] = createSignal(false);
  /** A registry plugin the plugin browser should open at (a bell entry asked for it). */
  const [pluginBrowserTarget, setPluginBrowserTarget] = createSignal<string | null>(null);
  const [appInfo, setAppInfo] = createSignal<AppInfo | null>(null);
  /** Counts `scriptsChanged` events: lists of scripts reload when it changes. */
  const [scriptsRevision, setScriptsRevision] = createSignal(0);
  /** Counts library changes (games changed, removed, scanned): lists outside the view reload. */
  const [libraryRevision, setLibraryRevision] = createSignal(0);
  /** The script whose dialog is open outside Settings (the bell's "Edit script"). */
  const [scriptEditorId, setScriptEditorId] = createSignal<string | null>(null);
  const [duplicatesOpen, setDuplicatesOpen] = createSignal(false);
  /** The random game dialog (it picks from the open view's games). */
  const [randomOpen, setRandomOpen] = createSignal(false);
  /** Text a link or `--search` asked Find a game to show; the app opens the bar with it. */
  const [commandSearch, setCommandSearch] = createSignal<string | null>(null);
  /**
   * The Combine groups dialog: the grouping field, the groups to start with and the merge being
   * edited, if any.
   */
  const [mergeDialog, setMergeDialog] = createSignal<{
    field: GroupBy;
    keys: string[];
    mergeId: string | null;
    /** Offer the whole library's groups, not the open view's (opened from Settings). */
    wholeLibrary?: boolean;
  } | null>(null);
  /** The list of a grouping field's combined groups (Combine groups… in the group menu). */
  const [mergeManager, setMergeManager] = createSignal<GroupBy | null>(null);
  /** A newer app version (checked after start); the title bar offers it. */
  const [update, setUpdate] = createSignal<api.UpdateInfo | null>(null);
  const [updateOpen, setUpdateOpen] = createSignal(false);
  /** Download progress while the update installs. */
  const [updateProgress, setUpdateProgress] = createSignal<api.UpdateProgress | null>(null);
  /** Whether the first-run setup or the "no IGDB key" hint shows; null until loaded. */
  const [setup, setSetup] = createSignal<SetupState | null>(null);
  /** The settings section to scroll to when the settings page opens next. */
  const [settingsSection, setSettingsSection] = createSignal<string | null>(null);
  const [coverVersions, setCoverVersions] = createStore<Record<string, number>>({});
  /** How often each game changed (by entry id): a key for what is loaded per game. */
  const [gameVersions, setGameVersions] = createStore<Record<string, number>>({});
  const [page, setPage] = createSignal<Page>("library");
  const [showStartPage, setShowStartPage] = createSignal(true);
  const [showStatisticsPage, setShowStatisticsPage] = createSignal(true);
  const [sidebarPages, setSidebarPages] = createSignal<SidebarPage[]>([]);
  const [startPageSettings, setStartPageSettings] = createSignal<StartPageSettings>({
    background: true,
    statistics: true,
    recentlyPlayed: true,
    recentlyAdded: true,
  });
  /** Price comparison sites offered in the + menu. */
  const [priceSites, setPriceSites] = createSignal<PriceSite[]>([]);
  /** The ids of the Add game menu's quick-access entries (Settings → Window and tray). */
  const [quickAccess, setQuickAccess] = createSignal<string[]>(["add:manual"]);
  /** Icons of the price sites by host (webview addresses); a site without one shows a globe. */
  const [siteIcons, setSiteIcons] = createSignal<Record<string, string>>({});
  /** Counts favicon arrivals (price sites and tool links), so their pictures are asked again. */
  const [siteIconsVersion, setSiteIconsVersion] = createSignal(0);
  const [startData, setStartData] = createSignal<StartPage | null>(null);
  // Set once the startup page was chosen; from then on the open page is remembered.
  const [started, setStarted] = createSignal(false);
  const [syncState, setSyncState] = createSignal<SyncState>(IDLE_SYNC);
  const [backgroundWork, setBackgroundWork] = createSignal<BackgroundWork>(IDLE_WORK);
  /** The running backup: files written of all (total 0 while it starts); null when none runs. */
  const [backupProgress, setBackupProgress] = createSignal<{ done: number; total: number } | null>(
    null,
  );
  /** Counts finished backups, so the backup list reloads. */
  const [backupsChanged, setBackupsChanged] = createSignal(0);
  /** Store accounts whose sign-in ended without the user signing out (sync panel). */
  const [accountWarnings, setAccountWarnings] = createSignal<AccountWarning[]>([]);
  /** A quit waits for the running backup: the quit dialog shows. */
  const [quitDuringBackup, setQuitDuringBackup] = createSignal(false);

  // Scroll offset of the library, kept while another page (settings) replaces it.
  const libraryScroll: Record<ViewMode, number> = { grid: 0, list: 0, details: 0 };

  // Groups of games in several stores that a toast already pointed out this session.
  const notifiedDuplicates = new Set<string>();

  /** After a sync: points out games that newly look like the same game in several stores. */
  async function checkDuplicates() {
    let found: Game[][];
    try {
      found = (await api.findDuplicates()) ?? [];
    } catch {
      return; // only a hint; the dialog shows errors
    }
    const keys = found.map((group) =>
      group
        .map((g) => g.id)
        .toSorted()
        .join(),
    );
    const fresh = keys.filter((key) => !notifiedDuplicates.has(key)).length;
    for (const key of keys) notifiedDuplicates.add(key);
    if (fresh === 0) return;
    pushToast("info", tr("duplicatesFound", { count: found.length }), {
      label: tr("review"),
      run: () => setDuplicatesOpen(true),
    });
  }

  // One status for every scan, however it started; one toast when the run ends.
  const syncTracker = createSyncTracker({
    onChange: setSyncState,
    onFinished: (state) => {
      if (!state.background) {
        const stores = state.entries.filter((e) => e.status === "done").map((e) => e.provider);
        pushToast("info", syncResultText(state), {
          label: trActivity("details"),
          run: () => void showSyncActivity(stores),
        });
      }
      void checkDuplicates();
      // The core records the end of a "sync all" right after its last store.
      setTimeout(() => void loadSyncTimes(), 500);
    },
  });

  const viewUi = createViewUi({ activeViewId });
  const { activeUi, updateUi, setViewUi, uiSaver, flushUi, loadViewUi } = viewUi;
  const selection = createSelection({
    games,
    pinnedGame,
    loadedGame,
    activeViewId,
    activeUi,
    updateUi,
    setPage,
    setDetailsOpen,
  });
  const {
    selectedId,
    selectedIds,
    selectedGames,
    selectedItem,
    setMulti,
    setSelectedId,
    selectGame,
  } = selection;

  let loadSeq = 0;
  /** Loads the selected game with all its data (again, after it changed). */
  async function loadSelectedGame(id: string) {
    const seq = ++loadSeq;
    let game: Game | null = null;
    try {
      game = (await api.getGame(id)) ?? null;
      if (game?.id !== id) game = null;
    } catch {
      // Shown as no game; the list reports errors.
    }
    if (seq === loadSeq && selectedId() === id) setLoadedGame({ id, game });
  }
  createEffect(
    on(selectedId, (id) => {
      if (id === null || loadedGame()?.id === id) return;
      // A game opened from elsewhere (a link, the tray) came with all its data.
      const pinned = untrack(pinnedGame);
      if (pinned?.id === id) setLoadedGame({ id, game: pinned });
      else void loadSelectedGame(id);
    }),
  );
  /** Loads the selected game again when the changed games `ids` include it (or a copy of it). */
  function reloadSelected(ids: readonly string[]) {
    const game = loadedGame()?.game;
    if (!game || selectedId() !== game.id) return;
    if (ids.includes(game.id) || game.copies.some((c) => ids.includes(c.id))) {
      void loadSelectedGame(game.id);
    }
  }
  const views = createViews({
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
  });
  const {
    sections,
    drafts,
    setKeyword,
    setSections,
    setDrafts,
    setViewCounts,
    setEditingViews,
    setLoading,
    seenSources,
    setSeenSources,
    viewState,
    refresh,
    scheduleRefresh,
    refreshChanged,
    selectView,
    openExplore,
    resetExplore,
    loadViews,
  } = views;
  const groups = createGroups({
    games,
    providers,
    categories,
    completion,
    seenSources,
    activeViewId,
    activeUi,
    updateUi,
    groupBy: views.groupBy,
    groupList: views.groupList,
  });
  const { sources, setGroupJump, setGroupMergesState } = groups;

  /**
   * Shows a game's details: in the open view when it contains the game, else in the first view
   * that does. A game no view contains opens in Explore with its filters reset (and is shown
   * over it when even those leave it out, e.g. a hidden game).
   */
  function openGamePage(game: Game | GameListItem) {
    // Which view shows the game depends on all its data (a filter may look at its notes).
    if (!isFullGame(game)) {
      void Promise.resolve()
        .then(() => api.getGame(game.id))
        .then((full) => full && openGamePage(full))
        .catch((error: unknown) => pushToast("error", errorMessage(error)));
      return;
    }
    const target = viewForGame(sections(), drafts(), activeViewId(), game);
    nav.forceNextStep();
    batch(() => {
      setPage("library");
      setKeyword(null);
      if (!target) resetExplore();
      setActiveViewId(target?.id ?? EXPLORE_ID);
      setPinnedGame(target ? null : game);
      // A group picked in the group list may not hold the game: show all groups.
      if (target) {
        updateUi(target.id, (state) =>
          Object.keys(state.pickedGroup).length === 0 ? state : { ...state, pickedGroup: {} },
        );
      }
      setLoadedGame({ id: game.id, game });
      setSelectedId(game.id);
      setDetailsOpen(true);
      setActivityGame(null);
    });
    scheduleRefresh(0);
  }

  let startSeq = 0;
  let startTimer: ReturnType<typeof setTimeout> | undefined;
  /** Loads the start page's shelves and stats. */
  async function loadStart(): Promise<void> {
    const seq = ++startSeq;
    try {
      const data = await api.startPage();
      if (seq === startSeq && data) setStartData(data);
    } catch (error) {
      if (seq === startSeq) pushToast("error", errorMessage(error));
    }
  }

  /** Reloads the start page soon, but only while it is open. */
  function scheduleStartRefresh(delay = REFRESH_DEBOUNCE_MS) {
    clearTimeout(startTimer);
    if (page() !== "home") return;
    startTimer = setTimeout(() => void loadStart(), delay);
  }

  function showHome() {
    if (!showStartPage()) return;
    batch(() => {
      setPage("home");
      setDetailsOpen(false);
    });
    void loadStart();
  }

  /** Shows an extension's page, if it is registered. */
  function showPluginPage(id: `plugin:${string}`) {
    if (!findPage(id)) return;
    batch(() => {
      setPage(id);
      setDetailsOpen(false);
    });
  }

  function showStatistics() {
    if (!showStatisticsPage()) return;
    batch(() => {
      setPage("statistics");
      setDetailsOpen(false);
    });
  }

  /** The game whose activity drawer is open. */
  const [activityGame, setActivityGame] = createSignal<GameListItem | null>(null);
  /** What the Activity page opened with. */
  const [activityRequest, setActivityRequest] = createSignal<ActivityRequest>({
    seq: 0,
    tab: "library",
    library: {},
    system: {},
  });
  let activitySeq = 0;
  /** The last `activityAdded` event (`seq` counts them): open logs reload. */
  const [activityChange, setActivityChange] = createSignal<{
    seq: number;
    gameIds: readonly string[];
  }>({ seq: 0, gameIds: [] });

  /** Opens the Activity page, filtered as asked (unfiltered without a request). */
  function showActivity(request: Omit<ActivityRequest, "seq"> = blankActivity()) {
    batch(() => {
      setActivityRequest({ ...request, seq: ++activitySeq });
      setActivityGame(null);
      setPage("activity");
      setDetailsOpen(false);
    });
  }

  /** Who a store's sync is recorded as: the store, or the plugin that brings it. */
  function storeActor(provider: string): Actor {
    const plugin = plugins().find((p) => p.providers.includes(provider));
    return plugin ? { kind: "plugin", id: plugin.id } : { kind: "store", id: provider };
  }

  /** Names for activity texts, from the stores, plugins and statuses the app knows. */
  const activityNames = {
    store: (id: string) => sources().find((s) => s.id === id)?.name ?? id,
    plugin: (id: string) => plugins().find((p) => p.id === id)?.name ?? id,
    status: (id: string) => completion().statuses.find((s) => s.id === id)?.name ?? null,
  };

  /**
   * The sync toast's "Details": the page filtered to that store's latest sync; for several
   * stores, the page as it is (their syncs are on top).
   */
  async function showSyncActivity(stores: readonly string[]) {
    const [only] = stores;
    if (stores.length !== 1 || only === undefined) return showActivity();
    const actor = storeActor(only);
    const who = actor.kind === "plugin" ? `plugin:${actor.id}` : `store:${only}`;
    const recent = await optional(() =>
      api.activityPage({ actors: [actor], kinds: [], includeSessions: false, limit: 10 }),
    );
    const latest = recent?.items.find(
      (item) => item.type === "batch" && (item.reason === "sync" || item.reason === "autoSync"),
    );
    if (!latest || latest.type !== "batch") {
      return showActivity({ ...blankActivity(), library: { who } });
    }
    showActivity({
      ...blankActivity(),
      library: { batchId: latest.id },
      batchLabel: `${actorLabel(actor, activityNames)} · ${formatClockTime(
        new Date(latest.startedAt).getTime(),
      )}`,
    });
  }

  /** Applies saved settings the app shell depends on (the start and statistics page switches). */
  function applySettings(settings: Settings) {
    setLanguage(settings.language);
    applyAppearance(settings.appearance);
    setShowStartPage(settings.showStartPage);
    setShowStatisticsPage(settings.showStatistics);
    setSidebarPages(settings.sidebarPages ?? []);
    if (settings.startPage) setStartPageSettings(settings.startPage);
    setPriceSites(settings.priceSites);
    if (settings.titleBar) setQuickAccess(settings.titleBar.quickAccess);
    setGroupMergesState(settings.groupMerges ?? {});
    if (
      (!settings.showStartPage && page() === "home") ||
      (!settings.showStatistics && page() === "statistics")
    ) {
      const first = allViews(sections())[0];
      if (first) selectView(first.id);
      else setPage("library");
    }
  }

  /** Opens the page chosen in the settings, once the views are loaded. */
  function openStartupPage(startup: StartupPage, lastPage: string | null) {
    const ids = allViews(sections()).map((v) => v.id);
    const target = startupTarget(startup, showStartPage(), lastPage, ids);
    if (target.kind === "home") showHome();
    else if (target.id !== null && target.id !== activeViewId()) selectView(target.id);
    setStarted(true);
  }

  const nav = createHistory({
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
  });

  // Remember the open start page or view for "The page I had open last" (never settings).
  createEffect(
    on([started, page, activeViewId], ([ready, current, viewId]) => {
      // Plugin pages come and go with their plugin: never the page to reopen.
      if (!ready || current === "settings" || current === "statistics" || current === "activity")
        return;
      if (isPluginPage(current)) return;
      const value = current === "home" ? HOME_PAGE : viewId;
      // Explore always starts fresh, so it is never reopened at startup.
      if (value === null || value === EXPLORE_ID) return;
      void Promise.resolve()
        .then(() => api.setLastPage(value))
        .catch(() => undefined);
    }),
  );

  // Today's playtime grows while a game runs.
  createEffect(
    on([page, running], ([current, ids]) => {
      if (current !== "home" || ids.size === 0) return;
      const timer = setInterval(() => void loadStart(), 60_000);
      onCleanup(() => clearInterval(timer));
    }),
  );

  async function loadSyncTimes() {
    try {
      const times = await api.syncTimes();
      if (times) setSyncTimes(times);
    } catch {
      // Only used for "last synced" labels.
    }
  }

  /** Stores and what they can do; signing in or out changes which ones can sync. */
  async function loadPlugins() {
    // A missing list (a stubbed api in tests) counts as no plugins.
    setPlugins((await api.listPlugins()) ?? []);
  }

  /** The update count for plugins from the registry; reads the cache, never the network. */
  async function loadPluginUpdates() {
    setPluginUpdates((await api.pluginUpdates()) ?? []);
  }

  async function loadProviders() {
    setProviders(await api.listProviders());
  }

  async function loadCategories() {
    try {
      setCategories((await api.listCategories()) ?? []);
    } catch (error) {
      pushToast("error", errorMessage(error));
    }
  }

  async function loadCompletion() {
    const settings = await optional(api.completionSettings);
    if (settings) setCompletion(settings);
  }

  /** Saves the completion statuses; games of removed ones get `replacements[id]`. */
  async function saveCompletion(
    settings: CompletionSettings,
    replacements: Record<string, string | null>,
  ): Promise<boolean> {
    try {
      setCompletion(await api.setCompletionSettings(settings, replacements));
      return true;
    } catch (error) {
      pushToast("error", errorMessage(error));
      return false;
    }
  }

  /** Sets the completion status of games and shows the result right away. */
  async function setCompletionStatus(ids: string[], status: string | null) {
    try {
      await api.setCompletionStatus(ids, status);
      // Reads only these games (all of the view for a large selection), like a core event does.
      refreshChanged(ids);
      reloadSelected(ids);
      const pinned = pinnedGame();
      if (pinned && ids.includes(pinned.id)) setPinnedGame(await api.getGame(pinned.id));
    } catch (error) {
      pushToast("error", errorMessage(error));
    }
  }

  /** Loads (again) the values of a list field for the filters. */
  async function loadValues(field: ListField) {
    const list = await optional(() => api.listValues(field));
    if (list) setValueLists((current) => ({ ...current, [field]: list }));
  }

  /** The name of a list filter value, from what is loaded (else the key itself). */
  function valueName(field: ListField, key: string): string {
    switch (field) {
      case "source":
        return sources().find((s) => s.id === key)?.name ?? key;
      case "category":
        return categories().find((c) => c.id === key)?.name ?? key;
      case "completionStatus":
        return completion().statuses.find((s) => s.id === key)?.name ?? key;
      default:
        return valueLists()[field]?.find((v) => v.key === key)?.name ?? key;
    }
  }

  /** Runs a category change in the core; the list follows through `categoriesChanged`. */
  async function editCategories<T>(action: () => Promise<T>): Promise<T | null> {
    try {
      return await action();
    } catch (error) {
      pushToast("error", errorMessage(error));
      return null;
    }
  }

  /** Shows the new order at once, then saves it (a failure reloads the saved one). */
  async function reorderCategories(ids: string[]) {
    const byId = new Map(categories().map((c) => [c.id, c]));
    setCategories(ids.flatMap((id) => byId.get(id) ?? []));
    if ((await editCategories(() => api.reorderCategories(ids))) === null) {
      await loadCategories();
    }
  }

  /** Gives a game exactly these categories and shows the result right away. */
  async function setGameCategories(id: string, categoryIds: string[]) {
    const game = await editCategories(() => api.setGameCategories(id, categoryIds));
    if (game) {
      upsertGame(game);
      if (pinnedGame()?.id === id) setPinnedGame(game);
    }
  }

  /** Opens a game's context menu; focus goes back to where it was when it closes. Pass the
   *  game when the open view may not contain it. */
  function openContextMenu(id: string, anchor: PopoverAnchor, game?: GameListItem) {
    setContextMenu({ id, anchor, returnTo: document.activeElement, game });
  }

  /** A game on a start page shelf (it isn't in the open view): the fresh copy for its menu. */
  function shelfGame(id: string): GameListItem | undefined {
    const data = startData();
    return [...(data?.recentlyPlayed ?? []), ...(data?.recentlyAdded ?? [])].find(
      (s) => s.game.id === id,
    )?.game;
  }

  function closeContextMenu(returnFocus: boolean) {
    const open = contextMenu();
    setContextMenu(null);
    if (returnFocus && open?.returnTo instanceof HTMLElement) {
      open.returnTo.focus({ preventScroll: true });
    }
  }
  async function loadLaunchers() {
    try {
      setLaunchers((await api.listLaunchers()) ?? []);
    } catch (error) {
      pushToast("error", errorMessage(error));
    }
  }

  /** Replaces one game in the list with a fresher copy (e.g. a command result). */
  function upsertGame(game: GameListItem | Game) {
    batch(() => {
      setGames((list) => list.map((g) => (g.id === game.id ? game : g)));
      if (isFullGame(game) && loadedGame()?.id === game.id) setLoadedGame({ id: game.id, game });
    });
  }

  /** The changed games `ids` (games or store copies) with the entries of the copies. */
  function withEntries(ids: readonly string[]): Set<string> {
    const all = new Set(ids);
    for (const id of ids) {
      const entry = entryOfCopy().get(id);
      if (entry !== undefined) all.add(entry);
    }
    return all;
  }

  function bumpCover(ids: readonly string[]) {
    batch(() => {
      for (const id of withEntries(ids)) setCoverVersions(id, (v) => (v ?? 0) + 1);
    });
  }

  function bumpGames(ids: readonly string[]) {
    batch(() => {
      for (const id of withEntries(ids)) setGameVersions(id, (v) => (v ?? 0) + 1);
    });
  }

  function imageUrl(game: GameListItem, path: string | null): string | null {
    if (path === null) return null;
    return `${convertFileSrc(path)}?v=${coverVersions[game.id] ?? 0}`;
  }

  function coverUrl(game: GameListItem): string | null {
    return imageUrl(game, game.coverPath);
  }

  function iconUrl(game: GameListItem): string | null {
    return imageUrl(game, game.iconPath);
  }

  function backgroundUrl(game: GameListItem): string | null {
    return imageUrl(game, game.backgroundPath);
  }

  function logoUrl(game: GameListItem): string | null {
    return imageUrl(game, game.logoPath);
  }

  // Copy id -> library entry id, for games combined from several stores.
  const entryOfCopy = createMemo(() => {
    const map = new Map<string, string>();
    for (const game of games()) for (const copy of game.copies) map.set(copy.id, game.id);
    return map;
  });

  /** Whether a game (any of its store copies) is running. */
  function isRunning(id: string): boolean {
    const ids = running();
    if (ids.has(id)) return true;
    for (const runningId of ids) if (entryOfCopy().get(runningId) === id) return true;
    return false;
  }

  function setRunningState(id: string, value: boolean) {
    setRunning((prev) => {
      if (prev.has(id) === value) return prev;
      const next = new Set(prev);
      if (value) next.add(id);
      else next.delete(id);
      return next;
    });
  }

  const { handleCoreEvent } = createEvents({
    syncTracker,
    selectedId,
    selectGame,
    setGames,
    reloadSelected,
    setRunningState,
    bumpCover,
    bumpGames,
    scheduleRefresh,
    refreshChanged,
    scheduleStartRefresh,
    setLibraryRevision,
    setScriptsRevision,
    setBackgroundWork,
    setBackupProgress,
    setBackupsChanged,
    setQuitDuringBackup,
    setActivityChange,
    setSiteIconsVersion,
    showToast,
    pushToast,
    loadSyncTimes,
    loadAccountWarnings,
    loadNotifications: notifications.loadNotifications,
    loadCategories,
    loadPlugins,
    loadPluginUpdates,
    loadProviders,
    loadSiteIcons,
  });

  /** The price sites' icons; asking for them also fetches missing or old ones in the background. */
  async function loadSiteIcons() {
    const icons = await optional(api.priceSiteIcons);
    if (icons) setSiteIcons(siteIconUrls(icons, convertFileSrc));
  }

  /** A sign-in can end during a scan (an expired session) or be renewed in settings. */
  async function loadAccountWarnings() {
    const warnings = await optional(api.accountWarnings);
    if (warnings) setAccountWarnings(warnings);
  }

  async function dismissAccountWarning(provider: string) {
    try {
      await api.dismissAccountWarning(provider);
      setAccountWarnings((list) => list.filter((w) => w.provider !== provider));
    } catch (error) {
      pushToast("error", errorMessage(error));
    }
  }

  /** Shows the messages the app queued for the UI (e.g. "another build was started"). */
  async function showNotices() {
    try {
      for (const notice of (await api.takeNotices()) ?? []) pushToast("info", notice);
    } catch (error) {
      pushToast("error", errorMessage(error));
    }
  }

  async function loadUpdate() {
    setUpdate((await api.availableUpdate()) ?? null);
  }

  /** Loads whether the first-run setup or the IGDB hint shows. */
  async function loadSetup() {
    setSetup((await api.setupState()) ?? null);
  }

  /** Ends the first-run setup (finished or skipped) and shows the IGDB hint if it now applies. */
  async function endSetup() {
    try {
      await api.finishSetup();
      await loadSetup();
    } catch (error) {
      pushToast("error", errorMessage(error));
      setSetup(null);
      setContextMenu(null);
      setGroupJump(null);
    }
  }

  async function dismissIgdbHint() {
    setSetup((current) => current && { ...current, showIgdbHint: false });
    try {
      await api.dismissIgdbHint();
    } catch (error) {
      pushToast("error", errorMessage(error));
    }
  }

  /** Opens the settings scrolled to one section. */
  function showSettingsSection(section: string) {
    setSettingsSection(section);
    setPage("settings");
  }

  /** Opens the update dialog when the tray asked for it. */
  async function showUpdateRequest() {
    try {
      if (!(await api.takeUpdateRequest())) return;
      await loadUpdate();
      if (update()) setUpdateOpen(true);
    } catch (error) {
      pushToast("error", errorMessage(error));
    }
  }

  /** Opens the game page the tray asked for (middle click or "Open game page" in its popup). */
  async function showGamePageRequest() {
    try {
      const id = await api.takeGamePageRequest();
      if (typeof id !== "string") return;
      openGamePage(await api.getGame(id));
    } catch (error) {
      pushToast("error", errorMessage(error));
    }
  }

  /** Opens Find a game on the text a `questkeep://search/…` link or `--search` asked for. */
  async function showSearchRequest() {
    try {
      const text = await api.takeSearchRequest();
      if (typeof text === "string" && text !== "") setCommandSearch(text);
    } catch (error) {
      pushToast("error", errorMessage(error));
    }
  }

  /** Loads initial data and subscribes to core events. Returns a cleanup function. */
  async function init(): Promise<() => void> {
    const unlisteners: (() => void)[] = [];
    let disposed = false;
    const keep = (fn: () => void) => {
      if (disposed) fn();
      else unlisteners.push(fn);
    };
    const subscribe = Promise.all([
      listen<CoreEvent>("core-event", (e) => handleCoreEvent(e.payload)).then(keep),
      listen("app-notice", () => void showNotices()).then(keep),
      listen<api.UpdateInfo>("update-available", (e) => setUpdate(e.payload)).then(keep),
      listen("show-update", () => void showUpdateRequest()).then(keep),
      listen("show-game", () => void showGamePageRequest()).then(keep),
      listen("search-games", () => void showSearchRequest()).then(keep),
      listen<api.UpdateProgress>("update-progress", (e) => setUpdateProgress(e.payload)).then(keep),
    ]);
    const loads = Promise.allSettled([
      loadProviders(),
      loadPlugins().catch(() => undefined),
      loadPluginUpdates().catch(() => undefined),
      loadCompletion(),
      api.appInfo().then(setAppInfo),
      api.runningGames().then((ids) => setRunning(new Set(ids))),
      // The list needs the open view first; the startup page needs the views and settings.
      // Neither settings nor the last page may keep the list from loading.
      Promise.all([
        loadViews(),
        optional(api.getSettings),
        optional(api.lastPage),
        optional(api.takeResumeState),
        loadViewUi().catch(() => undefined),
      ]).then(async ([, settings, lastPage, resume]) => {
        if (settings) {
          setLanguage(settings.language);
          applyAppearance(settings.appearance);
          // The user's own themes; one of them may be the chosen theme.
          void loadUserThemes().catch(() => undefined);
          setShowStartPage(settings.showStartPage);
          setShowStatisticsPage(settings.showStatistics);
          setSidebarPages(settings.sidebarPages ?? []);
          if (settings.startPage) setStartPageSettings(settings.startPage);
          setPriceSites(settings.priceSites);
          if (settings.titleBar) setQuickAccess(settings.titleBar.quickAccess);
          setGroupMergesState(settings.groupMerges ?? {});
        }
        void loadSiteIcons();
        // After an update the window opens where it was; otherwise on the startup page.
        const resumed = parseLocation(resume);
        if (resumed) {
          await nav.goTo(resumed);
          setStarted(true);
        } else openStartupPage(settings?.startupPage ?? { kind: "start" }, lastPage ?? null);
        return refresh();
      }),
      loadSyncTimes(),
      loadLaunchers(),
      loadCategories(),
      loadUpdate(),
      loadSetup(),
      loadAccountWarnings(),
      loadNotifications(),
    ]).then((results) => {
      for (const r of results)
        if (r.status === "rejected") pushToast("error", errorMessage(r.reason));
    });
    await Promise.all([subscribe.catch(() => undefined), loads]);
    window.addEventListener("beforeunload", flushUi);
    void showNotices();
    void showUpdateRequest();
    void showGamePageRequest();
    void showSearchRequest();
    // A system notification that arrived before the window listened (or while it was hidden).
    void checkOpenNotifications();
    const onVisible = () => {
      if (document.visibilityState === "visible") void checkOpenNotifications();
    };
    document.addEventListener("visibilitychange", onVisible);
    const unlistenFocus = Promise.resolve(
      api.onWindowFocusChanged((focused) => {
        if (focused) void checkOpenNotifications();
      }),
    ).catch(() => undefined);
    // A quit held back while the window did not exist yet (the app waited in the tray).
    void Promise.resolve(api.quitPending())
      .then((pending) => {
        if (pending === true) setQuitDuringBackup(true);
      })
      .catch(() => {});
    return () => {
      disposed = true;
      for (const fn of unlisteners) fn();
      window.removeEventListener("beforeunload", flushUi);
      document.removeEventListener("visibilitychange", onVisible);
      void unlistenFocus.then((fn) => (typeof fn === "function" ? fn() : undefined));
      uiSaver.flush();
      views.cancelScheduledRefresh();
      clearTimeout(startTimer);
    };
  }

  function reset() {
    views.cancelScheduledRefresh();
    resetRegistry();
    views.supersedeRefresh();
    batch(() => {
      setSections([]);
      setAccountWarnings([]);
      notifications.setNotifications([]);
      setScriptEditorId(null);
      setBackupProgress(null);
      setQuitDuringBackup(false);
      setUpdateProgress(null);
      setActiveViewId(null);
      setDrafts({});
      setKeyword(null);
      setViewCounts({});
      setEditingViews(false);
      setSyncTimes({ all: null, providers: {} });
      setLaunchers([]);
      setSiteIcons({});
      setCategories([]);
      uiSaver.cancel();
      setViewUi({});
      setPinnedGame(null);
      setGames([]);
      setLoadedGame(null);
      setLoading(false);
      setDetailsOpen(false);
      setPage("library");
      setShowStartPage(true);
      setShowStatisticsPage(true);
      setStartData(null);
      setStarted(false);
      nav.resetHistory();
      libraryScroll.grid = 0;
      libraryScroll.list = 0;
      libraryScroll.details = 0;
      syncTracker.reset();
      setBackgroundWork(IDLE_WORK);
      setRunning(new Set<string>());
      setProviders([]);
      setPlugins([]);
      setPluginUpdates([]);
      setPluginUpdatesOpen(false);
      setAppInfo(null);
      setUpdate(null);
      setUpdateOpen(false);
      setSetup(null);
      setContextMenu(null);
      setCombining(null);
      setMulti(new Set<string>());
      setGroupJump(null);
      setSettingsSection(null);
      setActivityGame(null);
      setActivityRequest({ ...blankActivity(), seq: 0 });
      setActivityChange({ seq: 0, gameIds: [] });
      setSeenSources(new Set<string>());
      notifications.setToasts([]);
    });
  }

  return {
    ...notifications.expose,
    ...viewUi.expose,
    ...selection.expose,
    ...views.expose,
    ...groups.expose,
    ...nav.expose,
    games,
    detailsOpen,
    running,
    providers,
    plugins,
    pluginUpdates,
    pluginUpdatesOpen,
    openPluginUpdates: () => setPluginUpdatesOpen(true),
    closePluginUpdates: () => setPluginUpdatesOpen(false),
    /** Opens Settings › Plugins with the plugin browser at one registry plugin. */
    openPluginBrowser: (id: string) => {
      setPluginBrowserTarget(id);
      showSettingsSection("plugins");
    },
    /** The plugin the browser should open at; reading it clears it. */
    takePluginBrowserTarget: () => {
      const id = pluginBrowserTarget();
      if (id !== null) setPluginBrowserTarget(null);
      return id;
    },
    pluginBrowserTarget,
    appInfo,
    duplicatesOpen,
    setDuplicatesOpen,
    randomOpen,
    setRandomOpen,
    commandSearch,
    setCommandSearch,
    showSearchRequest,
    mergeDialog,
    setMergeDialog,
    mergeManager,
    setMergeManager,
    loadProviders,
    loadPlugins,
    loadPluginUpdates,
    update,
    setUpdate,
    updateOpen,
    setUpdateOpen,
    updateProgress,
    setUpdateProgress,
    /** Downloads and installs the update; the start after it reopens this page. */
    installUpdate: () => api.installUpdate(JSON.stringify(nav.currentLocation())),
    checkDuplicates,
    /** The game whose context menu is open (fresh from the list), if any. */
    contextMenu: () => {
      const open = contextMenu();
      const game =
        open &&
        (games().find((g) => g.id === open.id) ??
          shelfGame(open.id) ??
          open.game ??
          selectedItem());
      if (!open || game?.id !== open.id) return null;
      // On a game of a multi-selection the menu acts on all selected games.
      const all = selectedGames();
      const several = all.length > 1 && selectedIds().has(game.id);
      return { game, games: several ? all : [game], anchor: open.anchor };
    },
    openContextMenu,
    closeContextMenu,
    combining,
    /** Opens the combine screen for these games (two or more). */
    openCombine: (ids: readonly string[]) => setCombining(ids.length > 1 ? [...ids] : null),
    closeCombine: () => setCombining(null),
    // completion statuses and filter values
    completion,
    loadCompletion,
    saveCompletion,
    setCompletionStatus,
    valueLists,
    loadValues,
    valueName,
    // categories
    categories,
    loadCategories,
    setGameCategories,
    createCategory: (name: string) => editCategories(() => api.createCategory(name)),
    setCategoryFilter: (id: string, filter: GameQuery | null) =>
      editCategories(() => api.setCategoryFilter(id, filter)),
    setCategoryAutoKeep: (id: string, keep: boolean) =>
      editCategories(() => api.setCategoryAutoKeep(id, keep)),
    renameCategory: (id: string, name: string) =>
      editCategories(() => api.renameCategory(id, name)),
    deleteCategory: (id: string) => editCategories(() => api.deleteCategory(id)),
    reorderCategories,
    mergeCategories: (from: string, into: string) =>
      editCategories(() => api.mergeCategories(from, into)),
    separateCategorySource: (id: string, source: string, name: string) =>
      editCategories(() => api.separateCategorySource(id, source, name)),
    syncState,
    syncBusy: () => isSyncBusy(syncState()),
    /** "Downloading …" while covers or details are queued, else null. */
    backgroundWorkLabel: () => backupLabel(backupProgress()) ?? workLabel(backgroundWork()),
    backupRunning: () => backupProgress() !== null,
    accountWarnings,
    loadAccountWarnings,
    dismissAccountWarning,
    backupsChanged,
    quitDuringBackup,
    setQuitDuringBackup,
    page,
    showSettings: () => setPage("settings"),
    priceSites,
    quickAccess,
    /** The icon address of a price site, or null (show the globe). */
    siteIconUrl: (url: string) => siteIconUrl(siteIcons(), url),
    siteIconsVersion,
    loadSiteIcons,
    showSettingsSection,
    takeSettingsSection: () => {
      const section = settingsSection();
      setSettingsSection(null);
      return section;
    },
    setup,
    loadSetup,
    endSetup,
    dismissIgdbHint,
    showHome,
    showStatisticsPage,
    showStatistics,
    activityGame,
    openActivityDrawer: (game: GameListItem) => setActivityGame(game),
    closeActivityDrawer: () => setActivityGame(null),
    activityRequest,
    activityChange,
    activityNames,
    showActivity,
    showSyncActivity,
    storeActor,
    showPluginPage,
    showStartPage,
    /** What the start page shows (Settings → General). */
    startPageSettings,
    startData,
    applySettings,
    showLibrary: () => setPage("library"),
    rememberLibraryScroll: (mode: ViewMode, top: number) => {
      libraryScroll[mode] = top;
    },
    libraryScroll: (mode: ViewMode) => libraryScroll[mode],
    // sync and launchers
    syncTimes,
    loadSyncTimes,
    launchers,
    loadLaunchers,
    openGamePage,
    showGamePageRequest,
    libraryRevision,
    upsertGame,
    bumpCover,
    /** How often the game `id` changed since the app started (a resource key). */
    gameVersion: (id: string) => gameVersions[id] ?? 0,
    coverUrl,
    iconUrl,
    backgroundUrl,
    logoUrl,
    isRunning,
    /** The bell's "Edit script" button: opens that script's dialog (rendered by the App). */
    openScriptEditor: (id: string) => setScriptEditorId(id),
    scriptEditorId,
    closeScriptEditor: () => setScriptEditorId(null),
    scriptsRevision,
    // lifecycle
    handleCoreEvent,
    init,
    reset,
  };
}

export const store = createRoot(createAppStore);
