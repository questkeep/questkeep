import { flush } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Game } from "../bindings/Game";
import type { GameQuery } from "../bindings/GameQuery";
import type { LibraryView } from "../bindings/LibraryView";
import type { ViewSection } from "../bindings/ViewSection";
import { makeGame, makePlugin, makeProvider } from "../test-utils";
import * as api from "./api";
import { addEventListener, disposePlugin } from "./extensions/registry";
import { defaultQuery } from "./query";
import { store } from "./store";
import { EXPLORE_ID } from "./views";

vi.mock("./api");
vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (p: string) => p,
  invoke: vi.fn<() => void>(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn<() => void>() }));

function noop() {}

const view = (id: string, query: Partial<GameQuery>): LibraryView => ({
  id,
  name: id,
  icon: "bookmark",
  query: { ...defaultQuery(), ...query },
  layout: "grid",
  group: "none",
  groupList: false,
  columns: [],
});

function testSections(): ViewSection[] {
  return [
    { id: "lib", name: "Library", views: [view("all", {}), view("fav", { favorite: "yes" })] },
    { id: "other", name: "Other", views: [view("hidden", { hidden: "hidden" })] },
  ];
}

beforeEach(() => {
  vi.clearAllMocks();
  store.reset();
});

describe("store", () => {
  it("ignores out-of-order list responses", async () => {
    const holder: { resolve: (g: Game[]) => void } = { resolve: noop };
    vi.mocked(api.listGames)
      .mockImplementationOnce(() => new Promise((r) => (holder.resolve = r)))
      .mockResolvedValueOnce([makeGame({ id: "new" })]);
    const first = store.refresh();
    await store.refresh();
    holder.resolve([makeGame({ id: "stale" })]);
    await first;
    expect(store.games().map((g) => g.id)).toEqual(["new"]);
  });

  it("tracks running games and toasts errors", () => {
    vi.mocked(api.getGame).mockResolvedValue(makeGame());
    store.handleCoreEvent({ type: "gameStarted", id: "g1" });
    flush();
    expect(store.isRunning("g1")).toBe(true);
    store.handleCoreEvent({ type: "gameStopped", id: "g1", sessionSeconds: 5 });
    flush();
    expect(store.isRunning("g1")).toBe(false);
    store.handleCoreEvent({ type: "gameError", id: "g1", message: "boom" });
    flush();
    expect(store.toasts()[0]?.message).toBe("boom");
  });

  it("keeps the selection by id across refreshes and clears it on removal", async () => {
    const a = makeGame({ id: "a" });
    const b = makeGame({ id: "b" });
    vi.mocked(api.listGames).mockResolvedValue([a, b]);
    await store.refresh();
    store.selectAndOpen("b");
    flush();
    vi.mocked(api.listGames).mockResolvedValue([b, a]);
    await store.refresh();
    expect(store.selectedIndex()).toBe(0);
    store.handleCoreEvent({ type: "gamesRemoved", ids: ["b"] });
    flush();
    expect(store.selectedId()).toBeNull();
    expect(store.detailsOpen()).toBe(false);
  });

  it("removes all games of one removal and still tells extensions of each", async () => {
    vi.mocked(api.listGames).mockResolvedValue([
      makeGame({ id: "a" }),
      makeGame({ id: "b" }),
      makeGame({ id: "c" }),
    ]);
    await store.refresh();
    const heard: unknown[] = [];
    addEventListener("test", "*", (event) => heard.push(event));
    flush();
    store.handleCoreEvent({ type: "gamesRemoved", ids: ["a", "c"] });
    flush();
    expect(store.games().map((g) => g.id)).toEqual(["b"]);
    expect(heard).toEqual([
      { type: "gamesRemoved", ids: ["a", "c"] },
      { type: "gameRemoved", id: "a" },
      { type: "gameRemoved", id: "c" },
    ]);
    disposePlugin("test");
  });

  it("lists the open view's games and keeps unsaved changes per view", async () => {
    vi.mocked(api.listGames).mockResolvedValue([]);
    vi.mocked(api.countGames).mockResolvedValue([]);
    vi.mocked(api.listViews).mockResolvedValue(testSections());
    await store.loadViews();
    expect(store.activeViewId()).toBe("all");

    store.selectView("fav");
    await vi.waitFor(() => expect(api.listGames).toHaveBeenCalled());
    expect(vi.mocked(api.listGames).mock.lastCall?.[0]).toMatchObject({ favorite: "yes" });

    store.setViewMode("list");
    flush();
    store.setKeyword("ha");
    flush();
    expect(store.hasDraft("fav")).toBe(true);
    expect(store.query().search).toBe("ha");

    // Switching keeps the draft but clears the keyword.
    store.selectView("all");
    flush();
    expect(store.keyword()).toBeNull();
    expect(store.viewMode()).toBe("grid");
    store.selectView("fav");
    flush();
    expect(store.viewMode()).toBe("list");

    store.resetView();
    flush();
    expect(store.hasDraft("fav")).toBe(false);
    expect(store.viewMode()).toBe("grid");
  });

  it("opens a game's page in a view that contains it", async () => {
    vi.mocked(api.listGames).mockResolvedValue([]);
    vi.mocked(api.countGames).mockResolvedValue([]);
    vi.mocked(api.listViews).mockResolvedValue(testSections());
    await store.loadViews();
    store.selectView("fav");
    flush();

    const hidden = makeGame({ id: "h", hidden: true });
    store.openGamePage(hidden);
    flush();
    expect(store.activeViewId()).toBe("hidden");
    expect(store.selectedId()).toBe("h");
    expect(store.detailsOpen()).toBe(true);

    // No view contains a hidden game without the Hidden view: Explore opens, filters reset.
    vi.mocked(api.listViews).mockResolvedValue(testSections().slice(0, 1));
    await store.loadViews();
    store.openExplore({ kind: "apps" });
    flush();
    store.selectView("all");
    flush();
    store.openGamePage(hidden);
    flush();
    expect(store.activeViewId()).toBe(EXPLORE_ID);
    expect(store.query().kind).toBe("both");
    expect(store.selectedGame()?.id).toBe("h");
  });

  it("ends a multi-selection when a game's page opens", async () => {
    vi.mocked(api.listGames).mockResolvedValue(["a", "b", "c", "d"].map((id) => makeGame({ id })));
    vi.mocked(api.countGames).mockResolvedValue([]);
    vi.mocked(api.listViews).mockResolvedValue(testSections());
    await store.loadViews();
    store.selectView("all");
    await vi.waitFor(() => expect(store.games()).toHaveLength(4));
    store.selectGame("a");
    flush();
    store.toggleSelect("b");
    flush();
    expect(store.isMulti()).toBe(true);

    store.openGamePage(makeGame({ id: "c" }));
    flush();
    expect(store.isMulti()).toBe(false);
    expect(store.selectedId()).toBe("c");
    expect(store.detailsOpen()).toBe(true);
    // Shift+click goes on from the opened game, not from the old selection.
    store.selectRange(["a", "b", "c", "d"], "d");
    flush();
    expect(store.selectedGames().map((game) => game.id)).toEqual(["c", "d"]);

    // A game of another view is selected there; the view left behind keeps its own selection.
    store.openGamePage(makeGame({ id: "h", hidden: true }));
    flush();
    expect(store.activeViewId()).toBe("hidden");
    expect(store.isMulti()).toBe(false);
    expect(store.selectedId()).toBe("h");
    store.selectView("all");
    flush();
    expect(store.selectedId()).toBe("d");
  });

  it("opens the game page the tray asked for, once", async () => {
    vi.mocked(api.listViews).mockResolvedValue(testSections());
    await store.loadViews();
    store.showSettings();
    vi.mocked(api.takeGamePageRequest).mockResolvedValueOnce("g").mockResolvedValueOnce(null);
    vi.mocked(api.getGame).mockResolvedValue(makeGame({ id: "g" }));
    await store.showGamePageRequest();
    expect(api.getGame).toHaveBeenCalledWith("g");
    expect(store.page()).toBe("library");
    expect(store.selectedId()).toBe("g");
    expect(store.detailsOpen()).toBe(true);

    // Already taken (the event and the window's start both ask): nothing happens.
    store.closeDetails();
    await store.showGamePageRequest();
    expect(store.detailsOpen()).toBe(false);
    expect(api.getGame).toHaveBeenCalledTimes(1);
  });

  it("hands a search from a link to Find a game, once", async () => {
    vi.mocked(api.takeSearchRequest)
      .mockResolvedValueOnce("hollow knight")
      .mockResolvedValueOnce(null);
    await store.showSearchRequest();
    expect(store.commandSearch()).toBe("hollow knight");
    store.setCommandSearch(null);
    await store.showSearchRequest();
    expect(store.commandSearch()).toBeNull();
  });

  it("reloads plugins, stores and the game list on pluginsChanged", async () => {
    vi.mocked(api.listPlugins).mockResolvedValue([makePlugin({ id: "p" })]);
    vi.mocked(api.listProviders).mockResolvedValue([makeProvider({ id: "p" })]);
    vi.mocked(api.listGames).mockResolvedValue([makeGame({ id: "g" })]);
    store.handleCoreEvent({ type: "pluginsChanged" });
    await vi.waitFor(() => expect(store.plugins().map((p) => p.id)).toEqual(["p"]));
    await vi.waitFor(() => expect(store.providers().map((p) => p.id)).toEqual(["p"]));
    await vi.waitFor(() => expect(store.games().map((g) => g.id)).toEqual(["g"]));
  });

  it("reads the plugin updates again on pluginUpdatesChanged", async () => {
    vi.mocked(api.pluginUpdates).mockResolvedValue([
      { id: "p", name: "P", installedVersion: "1.0.0", latestVersion: "1.1.0", notes: null },
    ]);
    expect(store.pluginUpdates()).toEqual([]);
    store.handleCoreEvent({ type: "pluginUpdatesChanged" });
    await vi.waitFor(() => expect(store.pluginUpdates().map((u) => u.id)).toEqual(["p"]));
  });

  it("opens and closes the Plugin updates dialog", () => {
    expect(store.pluginUpdatesOpen()).toBe(false);
    store.openPluginUpdates();
    flush();
    expect(store.pluginUpdatesOpen()).toBe(true);
    store.closePluginUpdates();
    flush();
    expect(store.pluginUpdatesOpen()).toBe(false);
  });

  it("reloads pictures only on imagesChanged, also for a store copy's change", async () => {
    const [own] = makeGame().copies;
    if (!own) throw new Error("makeGame gives every game its own copy");
    const copy = { ...own, id: "c2", source: "gog" };
    const game = makeGame({ coverPath: "x.jpg", copies: [own, copy] });
    vi.mocked(api.listGames).mockResolvedValue([game]);
    await store.refresh();
    expect(store.coverUrl(game)).toBe("x.jpg?v=0");
    store.handleCoreEvent({ type: "gamesChanged", ids: ["g1"] });
    flush();
    expect(store.coverUrl(game)).toBe("x.jpg?v=0");
    expect(store.gameVersion("g1")).toBe(1);
    store.handleCoreEvent({ type: "imagesChanged", ids: ["g1"] });
    flush();
    expect(store.coverUrl(game)).toBe("x.jpg?v=1");
    store.handleCoreEvent({ type: "imagesChanged", ids: ["c2"] });
    flush();
    expect(store.coverUrl(game)).toBe("x.jpg?v=2");
  });

  describe("changed games", () => {
    const alpha = makeGame({ id: "a", name: "Alpha", sortingName: "Alpha" });
    const beta = makeGame({ id: "b", name: "Beta", sortingName: "Beta" });

    beforeEach(async () => {
      vi.useFakeTimers();
      vi.mocked(api.listViews).mockResolvedValue(testSections());
      vi.mocked(api.countGames).mockResolvedValue([2, 0, 0]);
      vi.mocked(api.listGames).mockResolvedValue([alpha, beta]);
      await store.loadViews();
      store.selectView("all");
      await vi.runAllTimersAsync();
      vi.mocked(api.listGames).mockClear();
      vi.mocked(api.countGames).mockClear();
    });
    afterEach(() => vi.useRealTimers());

    it("reads only the changed games and counts the views once the changes settle", async () => {
      const covered = { ...beta, coverPath: "b.jpg" };
      vi.mocked(api.listGames).mockResolvedValue([covered]);
      store.handleCoreEvent({ type: "gamesChanged", ids: ["b"] });
      store.handleCoreEvent({ type: "gamesChanged", ids: ["a", "b"] });
      await vi.advanceTimersByTimeAsync(100);
      expect(api.listGames).toHaveBeenCalledTimes(1);
      expect(vi.mocked(api.listGames).mock.calls[0]?.[1]).toEqual(["b", "a"]);
      // Alpha no longer matches the view: it leaves; Beta is replaced in place.
      expect(store.games()).toEqual([covered]);
      expect(api.countGames).not.toHaveBeenCalled();
      await vi.advanceTimersByTimeAsync(500);
      expect(api.countGames).toHaveBeenCalledTimes(1);
    });

    it("reloads the view when a game joins it or many changed", async () => {
      const gamma = makeGame({ id: "g", name: "Gamma" });
      vi.mocked(api.listGames).mockResolvedValue([gamma]);
      store.handleCoreEvent({ type: "gamesChanged", ids: ["g"] });
      await vi.advanceTimersByTimeAsync(100);
      expect(api.listGames).toHaveBeenCalledTimes(2);
      expect(vi.mocked(api.listGames).mock.calls[1]?.[1]).toBeUndefined();

      vi.mocked(api.listGames).mockClear();
      const many = Array.from({ length: 101 }, (_, i) => `id${i}`);
      store.handleCoreEvent({ type: "gamesChanged", ids: many });
      await vi.advanceTimersByTimeAsync(100);
      expect(api.listGames).toHaveBeenCalledTimes(1);
      expect(vi.mocked(api.listGames).mock.calls[0]?.[1]).toBeUndefined();
    });

    it("keeps the list when only the table's columns change", async () => {
      const before = store.query();
      store.changeColumns(() => [{ id: "playtime", width: 120 }]);
      await vi.advanceTimersByTimeAsync(100);
      expect(store.query()).toBe(before);
      expect(api.listGames).not.toHaveBeenCalled();
    });
  });

  it("shows queued notices on start and when the app announces new ones", async () => {
    const handlers: Record<string, () => void> = {};
    const { listen } = await import("@tauri-apps/api/event");
    vi.mocked(listen).mockImplementation((name, handler) => {
      handlers[name] = handler as () => void;
      return Promise.resolve(() => undefined);
    });
    vi.mocked(api.listProviders).mockResolvedValue([]);
    vi.mocked(api.runningGames).mockResolvedValue([]);
    vi.mocked(api.listGames).mockResolvedValue([]);
    vi.mocked(api.appInfo).mockResolvedValue({
      version: "1",
      dataDir: "d",
      logsDir: "l",
      portable: false,
      devTools: false,
    });
    vi.mocked(api.takeNotices)
      .mockResolvedValueOnce(["Questkeep was started from another build"])
      .mockResolvedValueOnce(["second"]);
    await store.init();
    await vi.waitFor(() =>
      expect(store.toasts().map((t) => t.message)).toContain(
        "Questkeep was started from another build",
      ),
    );
    handlers["app-notice"]?.();
    await vi.waitFor(() => expect(store.toasts().map((t) => t.message)).toContain("second"));
  });
});
