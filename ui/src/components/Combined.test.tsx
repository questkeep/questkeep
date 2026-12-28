import { flush } from "solid-js";
import { fireEvent, render, screen, waitFor, within } from "../testing";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Game } from "../bindings/Game";
import { openUrl } from "@tauri-apps/plugin-opener";
import * as api from "../lib/api";
import { copiesOf, playCopy, storesOf } from "../lib/copies";
import { groupGames } from "../lib/grouping";
import { defaultQuery } from "../lib/query";
import { store } from "../lib/store";
import { matchesFilters } from "../lib/views";
import { allByTooltip, makeGame } from "../test-utils";
import { DetailsPanel } from "./DetailsPanel";
import { DuplicatesDialog } from "./DuplicatesDialog";
import { GameRow } from "./GameRow";
import { GameRowCompact } from "./GameRowCompact";
import { GameTile } from "./GameTile";

vi.mock("../lib/api");
vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (p: string) => p,
  invoke: vi.fn<() => void>(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn<() => void>() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn<() => void>() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn<() => Promise<void>>() }));

beforeEach(() => {
  vi.clearAllMocks();
  store.reset();
});

const copy = (id: string, source: string, installed: boolean, playtimeSeconds = 0) => ({
  id,
  source,
  sourceGameId: id,
  installed,
  playtimeSeconds,
  lastPlayed: null,
});

/** Rocket League in Steam (not installed, first) and Epic (installed). */
const rocket = (overrides: Partial<Game> = {}) =>
  makeGame({
    id: "rl",
    name: "Rocket League",
    source: "steam",
    sourceGameId: "252950",
    installed: true,
    copies: [copy("rl", "steam", false, 3600), copy("rl-epic", "epic", true)],
    ...overrides,
  });

const noop = () => undefined;

/** Opens the game page's More menu. */
const more = () => fireEvent.click(screen.getByRole("button", { name: "More actions" }));

/** One game in Steam and Epic, as two library entries. */
const group = (name: string, ids: [string, string]) => [
  makeGame({ id: ids[0], name, source: "steam" }),
  makeGame({ id: ids[1], name, source: "epic" }),
];

describe("copies", () => {
  it("lists stores once, plays the first installed copy and matches every store", () => {
    const game = rocket();
    expect(storesOf(game)).toEqual(["steam", "epic"]);
    expect(playCopy(game)?.id).toBe("rl-epic");
    expect(copiesOf(makeGame({ copies: [] }))).toHaveLength(1);
    const query = { ...defaultQuery(), sources: ["epic"] };
    expect(matchesFilters(query, game)).toBe(true);
    expect(matchesFilters({ ...query, sources: ["gog"] }, game)).toBe(false);
    const groups = groupGames([game], "source", {
      categories: [],
      sourceName: (id) => id,
      statuses: [],
    });
    expect(groups.map((g) => g.key)).toEqual(["epic", "steam"]);
  });

  it("counts a game as running while any of its copies runs", async () => {
    vi.mocked(api.listViews).mockResolvedValue([
      {
        id: "library",
        name: "Library",
        views: [
          {
            id: "all",
            name: "All games",
            icon: "library",
            query: defaultQuery(),
            layout: "grid",
            group: "none",
            groupList: false,
            columns: [],
          },
        ],
      },
    ]);
    vi.mocked(api.listGames).mockResolvedValue([rocket()]);
    vi.mocked(api.countGames).mockResolvedValue([1]);
    await store.loadViews();
    await store.refresh();
    expect(store.isRunning("rl")).toBe(false);
    store.handleCoreEvent({ type: "gameStarted", id: "rl-epic" });
    flush();
    expect(store.isRunning("rl")).toBe(true);
  });
});

describe("store icons", () => {
  it("shows every store in the grid, the table and the compact list", () => {
    const game = rocket();
    render(() => (
      <>
        <GameTile game={game} selected={false} onSelect={noop} onLaunch={noop} />
        <GameRow game={game} selected={false} onSelect={noop} onLaunch={noop} />
        <GameRowCompact game={game} selected={false} onSelect={noop} />
      </>
    ));
    const groups = document.querySelectorAll(".source-icons");
    expect(groups).toHaveLength(3);
    for (const icons of groups) expect(icons.children).toHaveLength(2);
    expect(allByTooltip("Steam, Epic")).toHaveLength(3);
    // The compact row puts the icons after the name.
    const compact = document.querySelector(".compact-row");
    const children = [...(compact?.children ?? [])].map((el) => el.className);
    expect(children.indexOf("compact-row__source")).toBeGreaterThan(
      children.indexOf("compact-row__name"),
    );
  });
});

describe("details of a combined game", () => {
  it("plays with a chosen store, prefers and separates copies", async () => {
    const game = rocket();
    vi.mocked(api.preferCopy).mockResolvedValue(game);
    vi.mocked(api.separateCopy).mockResolvedValue(game);
    render(() => <DetailsPanel game={game} onClose={() => undefined} />);

    await fireEvent.click(screen.getByRole("button", { name: "Play" }));
    expect(api.launchGame).toHaveBeenCalledWith("rl", null, null);

    await fireEvent.click(screen.getByRole("button", { name: "Choose how to start" }));
    const menu = screen.getByRole("menu", { name: "Stores" });
    expect(within(menu).getByRole("menuitem", { name: /Install with Steam/ })).toBeTruthy();
    await fireEvent.click(within(menu).getByRole("menuitem", { name: /Play with Epic/ }));
    await waitFor(() => expect(api.launchGame).toHaveBeenLastCalledWith("rl", "rl-epic", null));

    const stores = screen.getByRole("list", { name: "Stores" });
    expect(within(stores).getByText(/Not installed · preferred · 1h/)).toBeTruthy();
    await fireEvent.click(within(stores).getByRole("button", { name: "Epic actions" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Use this store first" }));
    expect(api.preferCopy).toHaveBeenCalledWith("rl-epic");
    await fireEvent.click(within(stores).getByRole("button", { name: "Steam actions" }));
    expect(screen.queryByRole("menuitem", { name: "Use this store first" })).toBeNull();
    await fireEvent.click(screen.getByRole("menuitem", { name: /Separate/ }));
    expect(api.separateCopy).toHaveBeenCalledWith("rl");
  });

  it("offers what the Library and News cards offer in the More menu too", async () => {
    const game = rocket();
    vi.mocked(api.preferCopy).mockResolvedValue(game);
    vi.mocked(api.separateCopy).mockResolvedValue(game);
    vi.mocked(api.setGameCategories).mockResolvedValue(game);
    vi.mocked(api.listCategories).mockResolvedValue([
      { id: "c1", name: "RPG", gameCount: 0, sources: [], autoFilter: null, autoKeep: false },
    ]);
    vi.mocked(api.gameNews).mockResolvedValue({
      items: [
        { title: "Patch", url: "https://n/1", date: null, source: "", snippet: "", image: null },
      ],
      allUrl: "https://n/all",
    });
    await store.loadCategories();
    render(() => <DetailsPanel game={game} onClose={() => undefined} />);
    await screen.findByText("Patch");

    await more();
    let menu = screen.getByRole("menu", { name: "More actions" });
    await fireEvent.click(within(menu).getByRole("menuitem", { name: /Open all news/ }));
    expect(openUrl).toHaveBeenCalledWith("https://n/all");

    await more();
    menu = screen.getByRole("menu", { name: "More actions" });
    await fireEvent.click(within(menu).getByRole("menuitem", { name: "Categories" }));
    await fireEvent.click(screen.getByRole("menuitemcheckbox", { name: "RPG" }));
    // Categories stay open for more changes, and are saved when the menu closes.
    expect(screen.getByRole("menu", { name: "Categories" })).toBeTruthy();
    expect(api.setGameCategories).not.toHaveBeenCalled();

    // One submenu per copy, with the copy's row actions.
    await fireEvent.click(within(menu).getByRole("menuitem", { name: "Epic" }));
    const epic = screen.getByRole("menu", { name: "Epic" });
    await fireEvent.click(within(epic).getByRole("menuitem", { name: "Use this store first" }));
    expect(api.preferCopy).toHaveBeenCalledWith("rl-epic");
    await waitFor(() => expect(api.setGameCategories).toHaveBeenCalledWith("rl", ["c1"]));

    await more();
    menu = screen.getByRole("menu", { name: "More actions" });
    await fireEvent.click(within(menu).getByRole("menuitem", { name: /^Steam/ }));
    const steam = screen.getByRole("menu", { name: "Steam" });
    expect(within(steam).queryByRole("menuitem", { name: "Use this store first" })).toBeNull();
    await fireEvent.click(within(steam).getByRole("menuitem", { name: /Separate/ }));
    expect(api.separateCopy).toHaveBeenCalledWith("rl");
  });

  it("tells two copies of one store apart everywhere", async () => {
    const game = makeGame({
      id: "bs",
      name: "Beat Saber",
      source: "steam",
      installed: true,
      copies: [
        { ...copy("bs", "steam", true), qualifier: "1.29.1" },
        { ...copy("bs-2", "steam", true), qualifier: "1.40.0" },
        copy("bs-epic", "epic", false),
      ],
    });
    vi.mocked(api.launchProfiles).mockRejectedValue(new Error("none"));
    render(() => <DetailsPanel game={game} onClose={() => undefined} />);

    const stores = screen.getByRole("list", { name: "Stores" });
    expect(within(stores).getByText("Steam · 1.29.1")).toBeTruthy();
    expect(within(stores).getByText("Steam · 1.40.0")).toBeTruthy();
    expect(within(stores).getByText("Epic")).toBeTruthy();
    expect(within(stores).getByRole("button", { name: "Steam · 1.40.0 actions" })).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: "Choose how to start" }));
    const play = screen.getByRole("menu", { name: "Stores" });
    expect(within(play).getByRole("menuitem", { name: /Play with Steam · 1.29.1/ })).toBeTruthy();
    expect(within(play).getByRole("menuitem", { name: /Play with Steam · 1.40.0/ })).toBeTruthy();
    await fireEvent.keyDown(play, { key: "Escape" });

    await fireEvent.click(screen.getByRole("button", { name: "More actions" }));
    const menu = screen.getByRole("menu", { name: "More actions" });
    expect(within(menu).getByRole("menuitem", { name: /^Steam · 1.29.1/ })).toBeTruthy();
    expect(within(menu).getByRole("menuitem", { name: /^Steam · 1.40.0/ })).toBeTruthy();
  });

  it("combines with a game picked by name", async () => {
    const steam = makeGame({ id: "s", name: "Rocket League", source: "steam" });
    const epic = makeGame({ id: "e", name: "Rocket League®", source: "epic" });
    vi.mocked(api.listGames).mockResolvedValue([steam, epic]);
    render(() => <DetailsPanel game={steam} onClose={() => undefined} />);
    expect(screen.queryByRole("button", { name: "Choose how to start" })).toBeNull();

    await fireEvent.click(screen.getByRole("button", { name: "More actions" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Manage" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Combine with another game…" }));
    const input = await screen.findByRole("combobox", { name: "Find a game" });
    expect((input as HTMLInputElement).value).toBe("Rocket League");
    await waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(1));
    expect(api.listGames).toHaveBeenCalledWith(
      expect.objectContaining({ search: "Rocket League", hidden: "all" }),
    );
    await fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(store.combining()).toEqual(["s", "e"]));
    expect(api.combineGames).not.toHaveBeenCalled();
  });
});

describe("DuplicatesDialog", () => {
  it("combines a group into its first game or marks it as different games", async () => {
    vi.mocked(api.findDuplicates).mockResolvedValue([
      group("Celeste", ["c1", "c2"]),
      group("Hades", ["h1", "h2"]),
    ]);
    vi.mocked(api.combineGames).mockResolvedValue(makeGame());
    render(() => <DuplicatesDialog onClose={() => undefined} />);
    await screen.findByRole("button", { name: "Combine Celeste" });
    expect(screen.getByRole("button", { name: "Combine all (2)" })).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: "Hades are different games" }));
    await waitFor(() => expect(api.dismissDuplicates).toHaveBeenCalledWith(["h1", "h2"]));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Combine Hades" })).toBeNull());
    await fireEvent.click(screen.getByRole("button", { name: "Combine Celeste" }));
    await waitFor(() => expect(api.combineGames).toHaveBeenCalledWith("c1", ["c2"]));
    await screen.findByText("No games found that are in more than one store.");
  });
});
