import { createEffect, createMemo, createSignal, onCleanup, onSettled, Show } from "solid-js";
import {
  DEFAULT_SPLIT_BREAKPOINT,
  isSplitWidth,
  readCssPx,
  readSplitBreakpoint,
} from "./lib/layoutMode";
import LoaderCircle from "@lucide/solid/icons/loader-circle";
import { translator } from "./i18n";
import { shellCommon } from "./i18n/shellCommon";
import { activity } from "./i18n/activity";
import { libraryGroupMerge } from "./i18n/libraryGroupMerge";
import { librarySidebar } from "./i18n/librarySidebar";
import { loadErrors } from "./i18n/loadErrors";
import { pluginUpdates } from "./i18n/pluginUpdates";
import { randomGame } from "./i18n/randomGame";
import { settingsPage } from "./i18n/settingsPage";
import { shellAddGame } from "./i18n/shellAddGame";
import { shellCombine } from "./i18n/shellCombine";
import { shellDuplicates } from "./i18n/shellDuplicates";
import { statistics } from "./i18n/statistics";
import { clampWidth } from "./lib/viewUi";
import { extensionStates, syncExtensions } from "./lib/extensions/host";
import { syncPluginThemes } from "./lib/pluginThemes";
import { findPage, isPluginPage, pluginOfPage } from "./lib/extensions/registry";
import { AddGameDialog } from "./components/AddGameDialog";
import { DuplicatesDialog } from "./components/DuplicatesDialog";
import { DialogBoundary, LoadBoundary } from "./components/LoadError";
import { RandomGameDialog } from "./components/RandomGameDialog";
import { GroupMergeDialog } from "./components/GroupMergeDialog";
import { GroupMergesDialog } from "./components/GroupMergesDialog";
import { ExtensionDialogs } from "./components/ExtensionDialogs";
import { ScriptEditorHost } from "./components/ScriptEditorHost";
import { FirstRunDialog } from "./components/FirstRunDialog";
import { CombineDialog } from "./components/CombineDialog";
import { GameContextMenu } from "./components/GameContextMenu";
import { MultiContextMenu } from "./components/MultiContextMenu";
import { MultiSelectPanel } from "./components/MultiSelectPanel";
import { PluginPage } from "./components/PluginPage";
import { IgdbHint } from "./components/IgdbHint";
import { DetailsPanel } from "./components/DetailsPanel";
import { UpdateDialog } from "./components/UpdateDialog";
import { DetailsView } from "./components/DetailsView";
import { EmptyDetails, type PanelPin } from "./components/PanelHeader";
import { Splitter } from "./components/Splitter";
import { GroupList } from "./components/GroupList";
import { GameGrid } from "./components/GameGrid";
import { GameList } from "./components/GameList";
import { HomePage } from "./components/HomePage";
import { SettingsPage } from "./components/settings/SettingsPage";
import { StatisticsPage } from "./components/StatisticsPage";
import { ActivityPage } from "./components/ActivityPage";
import { ActivityDrawer } from "./components/ActivityDrawer";
import { SafeModeBanner } from "./components/SafeModeBanner";
import { Sidebar } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { Toasts } from "./components/Toasts";
import { TooltipLayer } from "./components/Tooltip";
import { FilterPills } from "./components/FilterPills";
import { TopBar } from "./components/TopBar";
import { QuitDuringBackupDialog } from "./components/QuitDuringBackupDialog";
import type { CommandBarHandle } from "./components/CommandBar";
import type { KeywordFilterHandle } from "./components/KeywordFilter";
import { store } from "./lib/store";
import { themeEditor } from "./lib/themeEditor";
import { PluginUpdatesDialog } from "./components/settings/PluginUpdatesDialog";

const tr = translator(shellCommon);
const trActivity = translator(activity);
const trAdd = translator(shellAddGame);
const trCombine = translator(shellCombine);
const trDuplicates = translator(shellDuplicates);
const trLoad = translator(loadErrors);
const trMerge = translator(libraryGroupMerge);
const trRandom = translator(randomGame);
const trSettings = translator(settingsPage);
const trSidebar = translator(librarySidebar);
const trStats = translator(statistics);
const trUpdates = translator(pluginUpdates);

/** Grid and table views have the side panel; the details layout has its page instead. */
const isPanelView = () => store.viewMode() !== "details";

/** Fallbacks for the panel and list widths in theme.css (`--qk-details-width`, ...). */
const DEFAULT_SIZES = { panel: 380, panelMin: 320, list: 320, listMin: 240 };

/** A printable character typed without modifiers (space stays with the focused button). */
function isTypeToFilter(event: KeyboardEvent): boolean {
  return (
    event.key.length === 1 &&
    event.key !== " " &&
    event.key !== "/" &&
    !event.ctrlKey &&
    !event.altKey &&
    !event.metaKey
  );
}

/** Whether a key went to the game list (or nowhere in particular). */
function inLibrary(target: EventTarget | null): boolean {
  if (!(target instanceof Element) || target === document.body) return true;
  return (
    target.closest(".app__content") !== null && target.closest(".details, .dview__page") === null
  );
}

function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target.getAttribute("role") === "combobox" || // a Select: letters find options
    target.isContentEditable
  );
}

export function App() {
  const [adding, setAdding] = createSignal(false);
  const [contentWidth, setContentWidth] = createSignal(0);
  const [breakpoint, setBreakpoint] = createSignal(DEFAULT_SPLIT_BREAKPOINT);
  const [sizes, setSizes] = createSignal(DEFAULT_SIZES);
  let keywordFilter: KeywordFilterHandle | undefined;
  let commandBar: CommandBarHandle | undefined;
  // A `questkeep://search/…` link or `--search`: Find a game opens on its text.
  createEffect(
    () => store.commandSearch(),
    (text) => {
      if (text === null) return;
      store.setCommandSearch(null);
      commandBar?.focus(text);
    },
  );

  // Wide window: the panel can dock beside the library; narrow: it overlays it as a flyout.
  const split = () => isSplitWidth(contentWidth(), breakpoint());
  const docked = () => isPanelView() && split() && !store.panelFloating();
  // Unpinning swaps the docked panel for the floating one in place, so that one doesn't slide in.
  // The next time the panel opens it slides in again.
  const [unpinned, setUnpinned] = createSignal(false);
  createEffect(docked, (now, before) => {
    if (before === true && !now) setUnpinned(true);
  });
  createEffect(
    () => !store.detailsOpen() && !store.isMulti(),
    (closed) => {
      if (closed) setUnpinned(false);
    },
  );
  /** Dock/unpin only makes sense where the window is wide enough to dock. */
  const pin = (): PanelPin => (docked() ? "docked" : split() ? "floating" : null);
  const panelWidth = () =>
    clampWidth(store.panelWidth() ?? sizes().panel, sizes().panelMin, contentWidth());
  const listWidth = () =>
    clampWidth(store.listWidth() ?? sizes().list, sizes().listMin, contentWidth());

  // Extensions follow the plugin list: loaded, reloaded (a new revision) and unloaded with it.
  createEffect(
    () => store.plugins(),
    (plugins) => {
      void syncExtensions(plugins);
      // So do the themes plugins bring.
      void syncPluginThemes(plugins);
    },
  );
  onCleanup(() => void syncExtensions([]));
  onCleanup(() => void syncPluginThemes([]));
  const pluginPage = createMemo(() => findPage(store.page()));
  // An open plugin page whose plugin was unloaded gives way to the library; while the plugin
  // reloads, the page stays and shows the new version once it is there.
  createEffect(
    () => {
      const page = store.page();
      if (!isPluginPage(page) || pluginPage()) return false;
      return extensionStates()[pluginOfPage(page) ?? ""]?.status !== "loading";
    },
    (gone) => {
      if (gone) store.showLibrary();
    },
  );

  let contentObserver: ResizeObserver | undefined;
  onCleanup(() => contentObserver?.disconnect());
  function observeContent(element: HTMLElement) {
    setBreakpoint(readSplitBreakpoint(element));
    setSizes({
      panel: readCssPx(element, "--qk-details-width", DEFAULT_SIZES.panel),
      panelMin: readCssPx(element, "--qk-details-min-width", DEFAULT_SIZES.panelMin),
      list: readCssPx(element, "--qk-dview-list-width", DEFAULT_SIZES.list),
      listMin: readCssPx(element, "--qk-dview-list-min-width", DEFAULT_SIZES.listMin),
    });
    contentObserver = new ResizeObserver((entries) => {
      const rect = entries[0]?.contentRect;
      if (rect) setContentWidth(rect.width);
    });
    contentObserver.observe(element);
  }

  function onKeyDown(event: KeyboardEvent) {
    if (adding()) return;
    if ((event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === "n") {
      event.preventDefault();
      store.showNotifications();
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === "a") {
      event.preventDefault();
      store.showActivity();
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      commandBar?.focus();
      return;
    }
    if (store.page() !== "library") return;
    const typing = isTypingTarget(event.target);
    const wantsFilter =
      (event.ctrlKey && event.key.toLowerCase() === "f") ||
      (event.key === "/" && !event.ctrlKey && !event.metaKey && !typing);
    if (wantsFilter) {
      event.preventDefault();
      keywordFilter?.open();
    } else if (
      isTypeToFilter(event) &&
      !typing &&
      !store.editingViews() &&
      inLibrary(event.target)
    ) {
      // Typing over the games starts the filter with that character.
      event.preventDefault();
      keywordFilter?.open(event.key);
    } else if (event.key === "Escape" && store.viewMode() !== "details" && store.detailsOpen()) {
      store.closeDetails();
    }
  }

  onSettled(() => {
    let cleanup: (() => void) | undefined;
    let disposed = false;
    void store.init().then((fn) => {
      if (disposed) fn();
      else cleanup = fn;
    });

    window.addEventListener("keydown", onKeyDown);
    // An editor window shows its draft here.
    const stopEditorWindow = themeEditor.connect();

    return () => {
      stopEditorWindow();
      disposed = true;
      cleanup?.();
      window.removeEventListener("keydown", onKeyDown);
    };
  });

  return (
    <div class="app">
      <TitleBar onAdd={() => setAdding(true)} commandRef={(handle) => (commandBar = handle)} />
      <Sidebar />
      <div class="app__main">
        <SafeModeBanner />
        {/* Stays mounted (just hidden) on other pages so the filter box keeps its text. */}
        <div hidden={store.page() !== "library"}>
          <TopBar keywordRef={(handle) => (keywordFilter = handle)} />
          <FilterPills />
          <Show when={store.setup()?.showIgdbHint}>
            <IgdbHint />
          </Show>
        </div>
        <Show
          when={store.page() === "library"}
          fallback={
            <div class="app__content">
              <Show
                when={store.page() === "home"}
                fallback={
                  <Show
                    when={store.page() === "statistics"}
                    fallback={
                      <Show
                        when={store.page() === "activity"}
                        fallback={
                          <Show
                            when={isPluginPage(store.page())}
                            fallback={
                              <LoadBoundary name={trSettings("settings")}>
                                <SettingsPage />
                              </LoadBoundary>
                            }
                          >
                            <Show when={pluginPage()} keyed>
                              {(entry) => (
                                <LoadBoundary name={entry.page.title || trLoad("pluginPage")}>
                                  <PluginPage entry={entry} />
                                </LoadBoundary>
                              )}
                            </Show>
                          </Show>
                        }
                      >
                        <LoadBoundary name={trActivity("title")}>
                          <ActivityPage />
                        </LoadBoundary>
                      </Show>
                    }
                  >
                    <LoadBoundary name={trStats("title")}>
                      <StatisticsPage />
                    </LoadBoundary>
                  </Show>
                }
              >
                <LoadBoundary name={trSidebar("home")}>
                  <HomePage />
                </LoadBoundary>
              </Show>
            </div>
          }
        >
          <div
            class={[
              "app__content",
              {
                "app__content--unpinned": unpinned(),
                "app__content--loading": store.viewLoading(),
              },
            ]}
            ref={observeContent}
            style={{ "--qk-panel-width": `${panelWidth()}px` }}
          >
            <Show when={store.viewLoading()}>
              <div class="app__loading" role="status" aria-label={tr("loadingView")}>
                <LoaderCircle class="icon icon--spin" aria-hidden="true" />
              </div>
            </Show>
            <Show when={store.groupList()}>
              <GroupList />
            </Show>
            <Show
              when={isPanelView()}
              fallback={
                <DetailsView
                  listWidth={listWidth()}
                  minListWidth={sizes().listMin}
                  maxListWidth={Math.max(sizes().listMin, Math.floor(contentWidth() / 2))}
                />
              }
            >
              <Show when={store.viewMode() === "list"} fallback={<GameGrid docked={docked()} />}>
                <GameList docked={docked()} />
              </Show>
            </Show>
            <Show when={docked()}>
              <Splitter
                label={tr("detailsPanelWidth")}
                value={panelWidth()}
                min={sizes().panelMin}
                max={Math.max(sizes().panelMin, Math.floor(contentWidth() / 2))}
                grows="left"
                onChange={(width) => store.setPanelWidth(width)}
              />
              <Show
                when={store.isMulti()}
                fallback={
                  <Show when={store.selectedGame()} fallback={<EmptyDetails />}>
                    {(game) => (
                      <LoadBoundary name={trLoad("gamePage")}>
                        <DetailsPanel
                          game={game()}
                          split
                          pin="docked"
                          onClose={() => store.closeDetails()}
                        />
                      </LoadBoundary>
                    )}
                  </Show>
                }
              >
                <MultiSelectPanel
                  games={store.selectedGames()}
                  split
                  pin="docked"
                  onClose={() => store.clearSelection()}
                />
              </Show>
            </Show>
            <Show when={isPanelView() && !docked() && store.isMulti()}>
              <MultiSelectPanel
                games={store.selectedGames()}
                pin={pin()}
                onClose={() => store.clearSelection()}
              />
            </Show>
            <Show
              when={
                isPanelView() && !docked() && store.detailsOpen() && !store.isMulti()
                  ? store.selectedGame()
                  : undefined
              }
            >
              {(game) => (
                <LoadBoundary name={trLoad("gamePage")}>
                  <DetailsPanel game={game()} pin={pin()} onClose={() => store.closeDetails()} />
                </LoadBoundary>
              )}
            </Show>
          </div>
        </Show>
      </div>
      <Show when={adding()}>
        <DialogBoundary name={trAdd("addGame")} onClose={() => setAdding(false)}>
          <AddGameDialog onClose={() => setAdding(false)} />
        </DialogBoundary>
      </Show>
      <Show when={store.updateOpen() && store.update()}>
        {(update) => <UpdateDialog update={update()} onClose={() => store.setUpdateOpen(false)} />}
      </Show>
      <Show when={store.quitDuringBackup()}>
        <QuitDuringBackupDialog />
      </Show>
      <Show when={store.randomOpen()}>
        <DialogBoundary name={trRandom("title")} onClose={() => store.setRandomOpen(false)}>
          <RandomGameDialog onClose={() => store.setRandomOpen(false)} />
        </DialogBoundary>
      </Show>
      <Show when={store.duplicatesOpen()}>
        <DialogBoundary name={trDuplicates("title")} onClose={() => store.setDuplicatesOpen(false)}>
          <DuplicatesDialog onClose={() => store.setDuplicatesOpen(false)} />
        </DialogBoundary>
      </Show>
      <Show when={store.mergeManager()}>
        {(field) => (
          <DialogBoundary
            name={trMerge("managerTitle")}
            onClose={() => store.setMergeManager(null)}
          >
            <GroupMergesDialog field={field()} onClose={() => store.setMergeManager(null)} />
          </DialogBoundary>
        )}
      </Show>
      <Show when={store.mergeDialog()}>
        {(open) => (
          <DialogBoundary name={trMerge("title")} onClose={() => store.setMergeDialog(null)}>
            <GroupMergeDialog
              field={open().field}
              wholeLibrary={open().wholeLibrary}
              keys={open().keys}
              mergeId={open().mergeId}
              onClose={() => store.setMergeDialog(null)}
            />
          </DialogBoundary>
        )}
      </Show>
      <Show when={store.contextMenu()}>
        {(open) => (
          <Show
            when={open().games.length > 1}
            fallback={
              <GameContextMenu
                game={open().game}
                anchor={open().anchor}
                onDone={(returnFocus) => store.closeContextMenu(returnFocus)}
              />
            }
          >
            <MultiContextMenu
              games={open().games}
              anchor={open().anchor}
              onDone={(returnFocus) => store.closeContextMenu(returnFocus)}
            />
          </Show>
        )}
      </Show>
      <Show when={store.combining()}>
        {(ids) => (
          <DialogBoundary
            name={trCombine("title", { count: ids().length })}
            onClose={() => store.closeCombine()}
          >
            <CombineDialog ids={[...ids()]} onClose={() => store.closeCombine()} />
          </DialogBoundary>
        )}
      </Show>
      <Show when={store.setup()?.showSetup}>
        <FirstRunDialog />
      </Show>
      <Show when={store.scriptEditorId()}>
        {(id) => (
          <DialogBoundary name={trLoad("scriptEditor")} onClose={() => store.closeScriptEditor()}>
            <ScriptEditorHost id={id()} />
          </DialogBoundary>
        )}
      </Show>
      <Show when={store.pluginUpdatesOpen()}>
        <DialogBoundary name={trUpdates("title")} onClose={() => store.closePluginUpdates()}>
          <PluginUpdatesDialog onClose={() => store.closePluginUpdates()} />
        </DialogBoundary>
      </Show>
      <Show when={store.activityGame()} keyed>
        {(game) => (
          <DialogBoundary name={trActivity("title")} onClose={() => store.closeActivityDrawer()}>
            <ActivityDrawer game={game} onClose={() => store.closeActivityDrawer()} />
          </DialogBoundary>
        )}
      </Show>
      <ExtensionDialogs />
      <Toasts />
      <TooltipLayer />
    </div>
  );
}
