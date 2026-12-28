import { fireEvent, render, screen, waitFor, within } from "../testing";
import { createSignal, flush } from "solid-js";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as api from "../lib/api";
import { store } from "../lib/store";
import { makeGame } from "../test-utils";
import { DetailsPanel } from "./DetailsPanel";

vi.mock("../lib/api");
vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (p: string) => `asset://${p}`,
  invoke: vi.fn<() => void>(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn<() => void>() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn<() => void>() }));

beforeEach(() => {
  vi.clearAllMocks();
  store.reset();
});

async function loadProviders(canUninstall: boolean, launcherPages = false) {
  vi.mocked(api.listProviders).mockResolvedValue([
    {
      id: "steam",
      name: "Steam",
      icon: "<svg></svg>",
      canScan: true,
      canScanOwned: true,
      canUninstall,
      launcherPages,
      launcherClose: null,
      installed: true,
      syncable: true,
      addGameOptions: [],
      settings: { options: [], credentials: null, notice: null },
    },
  ]);
  vi.mocked(api.appInfo).mockResolvedValue({
    version: "0",
    dataDir: "",
    logsDir: "",
    portable: false,
    devTools: false,
  });
  vi.mocked(api.runningGames).mockResolvedValue([]);
  vi.mocked(api.listGames).mockResolvedValue([]);
  const { listen } = await import("@tauri-apps/api/event");
  vi.mocked(listen).mockResolvedValue(() => undefined);
  await store.init();
}

const steamGame = (overrides = {}) =>
  makeGame({ source: "steam", sourceGameId: "440", ...overrides });

const emptyMeta = () => ({
  description: null,
  releaseDate: null,
  developers: [],
  publishers: [],
  genres: [],
  tags: [],
  features: [],
  series: [],
  ageRatings: [],
  platforms: [],
  gameModes: [],
  themes: [],
  perspectives: [],
  regions: [],
  version: null,
  manual: null,
  criticScore: null,
  communityScore: null,
  installSize: null,
  timeToBeat: null,
  links: [],
});

/** What the Edit dialog loads: an IGDB description, no edits yet. */
function mockEditInfo() {
  vi.mocked(api.gameEditInfo).mockResolvedValue({
    edits: { meta: emptyMeta(), edited: [], hiddenLinks: [] },
    automatic: { ...emptyMeta(), description: "From IGDB" },
    automaticSources: { description: "igdb" },
    links: [],
    automaticSortingName: "Hades",
    sortingName: null,
    userImages: { cover: false, background: false, logo: false, icon: false },
    metadataLink: null,
    metadataName: null,
    automaticMetadataName: "",
  });
  vi.mocked(api.saveGameEdits).mockResolvedValue(makeGame());
  vi.mocked(api.getGame).mockResolvedValue(makeGame());
}

/** Opens the "More actions" menu and returns it. */
async function openMore() {
  await fireEvent.click(screen.getByRole("button", { name: "More actions" }));
  return screen.getByRole("menu", { name: "More actions" });
}

async function chooseMore(name: string | RegExp) {
  const menu = await openMore();
  await fireEvent.click(within(menu).getByRole("menuitem", { name }));
}

/** Chooses an entry of the More menu's Manage submenu. */
async function chooseManage(name: string | RegExp) {
  const menu = await openMore();
  await fireEvent.click(within(menu).getByRole("menuitem", { name: "Manage" }));
  const manage = screen.getByRole("menu", { name: "Manage" });
  await fireEvent.click(within(manage).getByRole("menuitem", { name }));
}

/** Whether the More menu offers Uninstall; closes it again. */
async function offered() {
  const menu = await openMore();
  const item = within(menu).queryByRole("menuitem", { name: "Uninstall…" });
  await fireEvent.keyDown(menu, { key: "Escape" });
  return item !== null;
}

describe("DetailsPanel", () => {
  it("shows the logo instead of the title text and keeps the heading", () => {
    const { container } = render(() => (
      <DetailsPanel
        game={makeGame({ logoPath: "C:/data/images/logos/g1.png" })}
        onClose={vi.fn<() => void>()}
      />
    ));
    const heading = screen.getByRole("heading", { name: "Hades" });
    expect(within(heading).getByText("Hades")).toHaveClass("visually-hidden");
    const logo = container.querySelector<HTMLImageElement>(".details__logo img");
    expect(logo?.getAttribute("src")).toContain("logos/g1.png");
    expect(logo?.getAttribute("alt")).toBe("");
  });

  it("shows the title text without a logo, and again when the logo fails to load", async () => {
    const none = render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    expect(none.container.querySelector(".details__logo img")).toBeNull();
    expect(screen.getByRole("heading", { name: "Hades" })).not.toHaveClass("details__title--logo");
    none.unmount();

    const { container } = render(() => (
      <DetailsPanel
        game={makeGame({ logoPath: "C:/data/images/logos/g1.png" })}
        onClose={vi.fn<() => void>()}
      />
    ));
    const logo = container.querySelector(".details__logo img");
    expect(logo).not.toBeNull();
    if (logo) await fireEvent.error(logo);
    expect(container.querySelector(".details__logo img")).toBeNull();
    const heading = screen.getByRole("heading", { name: "Hades" });
    expect(heading).not.toHaveClass("details__title--logo");
    expect(heading).toHaveTextContent("Hades");
  });

  it("launches the game with Play", async () => {
    vi.mocked(api.launchGame).mockResolvedValue(undefined);
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    await fireEvent.click(screen.getByRole("button", { name: "Play" }));
    expect(api.launchGame).toHaveBeenCalledWith("g1", null, null);
  });

  it("shows launch errors", async () => {
    vi.mocked(api.launchGame).mockRejectedValue("exe not found");
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    await fireEvent.click(screen.getByRole("button", { name: "Play" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("exe not found");
  });

  it("disables Play while the game is running", () => {
    store.handleCoreEvent({ type: "gameStarted", id: "g1" });
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    expect(screen.getByRole("button", { name: "Running…" })).toBeDisabled();
  });

  it("renames in the Edit dialog, opened with the button or F2", async () => {
    mockEditInfo();
    vi.mocked(api.updateGame).mockResolvedValue(makeGame({ name: "Hades II" }));
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    await fireEvent.keyDown(window, { key: "F2" });
    const dialog = screen.getByRole("dialog", { name: "Edit game" });
    const input = await within(dialog).findByRole("textbox", { name: "Name" });
    await fireEvent.input(input, { target: { value: "Hades II" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(api.updateGame).toHaveBeenCalledWith("g1", {
        name: "Hades II",
        favorite: null,
        hidden: null,
        detectLaunches: null,
        ignoredProcesses: null,
        playAction: null,
      }),
    );
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("saves playtime tracking settings from the Edit dialog", async () => {
    mockEditInfo();
    vi.mocked(api.updateGame).mockResolvedValue(makeGame());
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    await fireEvent.keyDown(window, { key: "F2" });
    const dialog = screen.getByRole("dialog", { name: "Edit game" });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Running time tracking" }));
    await fireEvent.click(
      within(dialog).getByRole("checkbox", {
        name: "Record running time when started outside Questkeep",
      }),
    );
    await fireEvent.input(within(dialog).getByRole("textbox", { name: "Ignored programs" }), {
      target: { value: " Launcher.exe \n\n*patcher*" },
    });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(api.updateGame).toHaveBeenCalledWith(
      "g1",
      expect.objectContaining({
        detectLaunches: false,
        ignoredProcesses: ["Launcher.exe", "*patcher*"],
      }),
    );
  });

  it("discards the edits on Cancel and changes no game fields when nothing changed", async () => {
    mockEditInfo();
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    await fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    let dialog = screen.getByRole("dialog", { name: "Edit game" });
    await fireEvent.input(await within(dialog).findByRole("textbox", { name: "Name" }), {
      target: { value: "Other" },
    });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("heading", { name: "Hades" })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    dialog = screen.getByRole("dialog", { name: "Edit game" });
    expect(await within(dialog).findByRole("textbox", { name: "Name" })).toHaveValue("Hades");
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(api.updateGame).not.toHaveBeenCalled();
    expect(api.saveGameEdits).toHaveBeenCalledWith(
      "g1",
      expect.objectContaining({ edits: expect.objectContaining({ edited: [] }) }),
    );
  });

  it("keeps edited metadata and goes back to the automatic value", async () => {
    mockEditInfo();
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    await fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    const dialog = screen.getByRole("dialog", { name: "Edit game" });
    const description = await within(dialog).findByRole("textbox", { name: /Description/ });
    expect(within(dialog).getByText("from IGDB")).toBeTruthy();
    await fireEvent.input(description, { target: { value: "Mine" } });
    expect(within(dialog).getByRole("button", { name: /General\s*1 edited/ })).toBeTruthy();
    await fireEvent.click(within(dialog).getByRole("button", { name: "Use IGDB value" }));
    expect(description).toHaveValue("From IGDB");
    await fireEvent.input(description, { target: { value: "Mine" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(api.saveGameEdits).toHaveBeenCalledWith(
        "g1",
        expect.objectContaining({
          edits: expect.objectContaining({
            edited: ["description"],
            meta: expect.objectContaining({ description: "Mine" }),
          }),
        }),
      ),
    );
  });

  it("applies a chosen image file on Save and shows errors", async () => {
    mockEditInfo();
    const { open } = await import("@tauri-apps/plugin-dialog");
    vi.mocked(open).mockResolvedValue("C:\\img\\new.png");
    vi.mocked(api.setUserImage).mockRejectedValueOnce("Unsupported image");
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    await fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    const dialog = screen.getByRole("dialog", { name: "Edit game" });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Images" }));
    const [chooseCover] = within(dialog).getAllByRole("button", { name: "Choose file…" });
    if (chooseCover) await fireEvent.click(chooseCover);
    await waitFor(() => expect(open).toHaveBeenCalled());
    expect(api.setUserImage).not.toHaveBeenCalled();
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Unsupported image");
    expect(api.setUserImage).toHaveBeenCalledWith("g1", "cover", "C:\\img\\new.png");
  });

  it("edits the launch of a manually added game as its profile", async () => {
    mockEditInfo();
    vi.mocked(api.updateGame).mockResolvedValue(makeGame());
    const profiles = {
      profiles: [
        {
          id: "g1",
          name: "Executable",
          customName: null,
          copyId: "g1",
          source: "manual",
          own: false,
          args: null,
          action: null,
          argsSupported: true,
          installed: true,
        },
      ],
      defaultId: null,
      playId: "g1",
    };
    vi.mocked(api.launchProfiles).mockResolvedValue(profiles);
    vi.mocked(api.replaceLaunchProfiles).mockResolvedValue(profiles);
    vi.mocked(api.getGame).mockResolvedValue(makeGame());
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    await fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    const dialog = screen.getByRole("dialog", { name: "Edit game" });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Launch" }));
    await fireEvent.click(await within(dialog).findByRole("button", { name: "Executable" }));
    await fireEvent.input(within(dialog).getByRole("textbox", { name: "Arguments" }), {
      target: { value: "-windowed" },
    });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save profile" }));
    expect(api.updateGame).not.toHaveBeenCalled();
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(api.updateGame).toHaveBeenCalledWith(
        "g1",
        expect.objectContaining({
          playAction: expect.objectContaining({ args: "-windowed" }),
        }),
      ),
    );
  });

  it("toggles favorite with an icon button", async () => {
    vi.mocked(api.updateGame).mockResolvedValue(makeGame({ favorite: true }));
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    const button = screen.getByRole("button", { name: "Favorite" });
    expect(button).toHaveAttribute("aria-pressed", "false");
    await fireEvent.click(button);
    await waitFor(() =>
      expect(api.updateGame).toHaveBeenCalledWith(
        "g1",
        expect.objectContaining({ favorite: true, name: null }),
      ),
    );
  });

  it("toggles hidden and reflects the current state", async () => {
    vi.mocked(api.updateGame).mockResolvedValue(makeGame({ hidden: false }));
    render(() => <DetailsPanel game={makeGame({ hidden: true })} onClose={vi.fn<() => void>()} />);
    const button = screen.getByRole("button", { name: "Hidden" });
    expect(button).toHaveAttribute("aria-pressed", "true");
    await fireEvent.click(button);
    await waitFor(() =>
      expect(api.updateGame).toHaveBeenCalledWith(
        "g1",
        expect.objectContaining({ hidden: false, name: null }),
      ),
    );
  });

  it("shows the game ID and copies its ID, start link or start command", async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    vi.mocked(api.gameLinks).mockResolvedValue({
      id: "g1",
      url: "questkeep://start/g1",
      command: '"/opt/questkeep/questkeep" --start g1',
    });
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    expect(screen.getByText("g1", { selector: "code" })).toBeInTheDocument();
    const button = screen.getByRole("button", {
      name: "Copy the game ID, start link or start command",
    });
    await fireEvent.click(button);
    await fireEvent.click(screen.getByRole("menuitem", { name: "Copy start link" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("questkeep://start/g1"));
    await fireEvent.click(button);
    await fireEvent.click(screen.getByRole("menuitem", { name: "Copy start command" }));
    await waitFor(() =>
      expect(writeText).toHaveBeenLastCalledWith('"/opt/questkeep/questkeep" --start g1'),
    );
  });

  it("requires a confirm step before removing", async () => {
    vi.mocked(api.removeGame).mockResolvedValue(undefined);
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    await chooseMore("Remove from library…");
    expect(api.removeGame).not.toHaveBeenCalled();
    const dialog = screen.getByRole("dialog", { name: "Remove game" });
    // A manual game has nothing a sync could bring back.
    expect(within(dialog).queryByRole("checkbox")).toBeNull();
    await fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(api.removeGame).toHaveBeenCalledWith("g1", false));
  });

  it("offers to keep a removed store game out of later syncs", async () => {
    vi.mocked(api.removeGame).mockResolvedValue(undefined);
    const game = makeGame({ source: "steam", sourceGameId: "10" });
    render(() => <DetailsPanel game={game} onClose={vi.fn<() => void>()} />);
    await chooseMore("Remove from library…");
    const dialog = screen.getByRole("dialog", { name: "Remove game" });
    expect(
      within(dialog).getByRole("checkbox", { name: "Don't import again when syncing" }),
    ).toBeChecked();
    await fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(api.removeGame).toHaveBeenCalledWith("g1", true));
  });

  it("keeps an open confirmation when the list refreshes the same game", async () => {
    const [game, setGame] = createSignal(makeGame());
    render(() => <DetailsPanel game={game()} onClose={vi.fn<() => void>()} />);
    await chooseMore("Remove from library…");
    // A refresh: a new object for the same game.
    setGame(makeGame({ playtimeSeconds: 60 }));
    flush();
    expect(screen.getByRole("dialog", { name: "Remove game" })).toBeTruthy();
    // Another game: the confirmation closes.
    setGame(makeGame({ id: "g2" }));
    flush();
    expect(screen.queryByRole("dialog", { name: "Remove game" })).toBeNull();
  });

  describe("Show in the launcher", () => {
    it("opens the game's page in its store's launcher", async () => {
      vi.mocked(api.openLauncherPage).mockResolvedValue(undefined);
      await loadProviders(false, true);
      render(() => <DetailsPanel game={steamGame()} onClose={vi.fn<() => void>()} />);
      await chooseMore("Show in Steam");
      await waitFor(() => expect(api.openLauncherPage).toHaveBeenCalledWith("g1", "g1"));
    });

    it("is hidden for stores without launcher pages", async () => {
      await loadProviders(true);
      render(() => <DetailsPanel game={steamGame()} onClose={vi.fn<() => void>()} />);
      const menu = await openMore();
      expect(within(menu).queryByRole("menuitem", { name: /Show in/ })).toBeNull();
    });
  });

  describe("Uninstall", () => {
    it("is offered for installed games of providers that support it", async () => {
      await loadProviders(true);
      render(() => <DetailsPanel game={steamGame()} onClose={vi.fn<() => void>()} />);
      expect(await offered()).toBe(true);
    });

    it("is hidden for unsupported providers, manual games and uninstalled games", async () => {
      await loadProviders(false);
      const { unmount } = render(() => (
        <DetailsPanel game={steamGame()} onClose={vi.fn<() => void>()} />
      ));
      expect(await offered()).toBe(false);
      unmount();
      await loadProviders(true);
      const manual = render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
      expect(await offered()).toBe(false);
      manual.unmount();
      render(() => (
        <DetailsPanel game={steamGame({ installed: false })} onClose={vi.fn<() => void>()} />
      ));
      expect(await offered()).toBe(false);
    });

    it("asks for confirmation, focuses Cancel and only then uninstalls", async () => {
      vi.mocked(api.uninstallGame).mockResolvedValue(undefined);
      await loadProviders(true);
      render(() => <DetailsPanel game={steamGame()} onClose={vi.fn<() => void>()} />);
      await chooseMore("Uninstall…");
      expect(api.uninstallGame).not.toHaveBeenCalled();
      const dialog = screen.getByRole("dialog", { name: "Uninstall game" });
      expect(
        within(dialog).getByText(/Uninstall “Hades”\? The store will ask to confirm\./),
      ).toBeVisible();
      await waitFor(() =>
        expect(within(dialog).getByRole("button", { name: "Cancel" })).toHaveFocus(),
      );
      await fireEvent.click(within(dialog).getByRole("button", { name: "Uninstall" }));
      await waitFor(() => expect(api.uninstallGame).toHaveBeenCalledWith("g1", "g1"));
    });

    it("cancels with the Cancel button or Escape", async () => {
      await loadProviders(true);
      render(() => <DetailsPanel game={steamGame()} onClose={vi.fn<() => void>()} />);
      await chooseMore("Uninstall…");
      await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
      expect(screen.queryByRole("dialog")).toBeNull();
      await chooseMore("Uninstall…");
      await fireEvent.keyDown(screen.getByRole("button", { name: "Cancel" }), { key: "Escape" });
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(api.uninstallGame).not.toHaveBeenCalled();
    });

    it("shows an error when the uninstall can't be started", async () => {
      vi.mocked(api.uninstallGame).mockRejectedValue("Could not start the uninstall");
      await loadProviders(true);
      render(() => <DetailsPanel game={steamGame()} onClose={vi.fn<() => void>()} />);
      await chooseMore("Uninstall…");
      await fireEvent.click(screen.getByRole("button", { name: "Uninstall" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("Could not start the uninstall");
    });
  });

  it("offers Install instead of Play for games that are not installed", async () => {
    vi.mocked(api.installGame).mockResolvedValue(undefined);
    render(() => (
      <DetailsPanel game={makeGame({ installed: false })} onClose={vi.fn<() => void>()} />
    ));
    expect(screen.queryByRole("button", { name: "Play" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Install" }));
    expect(api.installGame).toHaveBeenCalledWith("g1", null);
    expect(api.launchGame).not.toHaveBeenCalled();
  });

  it("shows metadata with a formatted release date", () => {
    render(() => (
      <DetailsPanel
        game={makeGame({
          description: "First line.\nSecond line.",
          releaseDate: "2020-09-17",
          developers: ["Supergiant Games"],
          publishers: ["Supergiant Games", "Other Co"],
          genres: ["Roguelike", "Action"],
        })}
        onClose={vi.fn<() => void>()}
      />
    ));
    expect(screen.getByText(/First line./)).toHaveTextContent("Second line.");
    expect(screen.getByText("Released").nextElementSibling).toHaveTextContent(/2020/);
    expect(screen.getByText("Released").nextElementSibling).toHaveTextContent(/17/);
    expect(screen.getByText("Developer").nextElementSibling).toHaveTextContent("Supergiant Games");
    expect(screen.getByText("Publishers").nextElementSibling).toHaveTextContent(
      "Supergiant Games, Other Co",
    );
    const chips = screen.getByRole("list", { name: "Genres" });
    expect(chips).toHaveTextContent("Roguelike");
    expect(chips).toHaveTextContent("Action");
  });

  it("shows year-only and month-only release dates", () => {
    const { unmount } = render(() => (
      <DetailsPanel game={makeGame({ releaseDate: "1999" })} onClose={vi.fn<() => void>()} />
    ));
    expect(screen.getByText("Released").nextElementSibling).toHaveTextContent(/^1999$/);
    unmount();
    render(() => (
      <DetailsPanel game={makeGame({ releaseDate: "2011-11" })} onClose={vi.fn<() => void>()} />
    ));
    const text = screen.getByText("Released").nextElementSibling?.textContent ?? "";
    expect(text).toContain("2011");
    expect(text).not.toMatch(/\b1\b/);
  });

  it("clamps long descriptions behind Show more", async () => {
    render(() => (
      <DetailsPanel
        game={makeGame({ description: "Lorem ipsum ".repeat(60) })}
        onClose={vi.fn<() => void>()}
      />
    ));
    const more = screen.getByRole("button", { name: "Show more" });
    expect(more).toHaveAttribute("aria-expanded", "false");
    await fireEvent.click(more);
    expect(screen.getByRole("button", { name: "Show less" })).toHaveAttribute(
      "aria-expanded",
      "true",
    );
    expect(document.querySelector(".description__text--clamped")).toBeNull();
  });

  it("shows the background image when there is one", () => {
    const { container } = render(() => (
      <DetailsPanel
        game={makeGame({ backgroundPath: "C:\\bg\\a.jpg" })}
        onClose={vi.fn<() => void>()}
      />
    ));
    expect(container.querySelector(".details__hero img")?.getAttribute("src")).toBe(
      "asset://C:\\bg\\a.jpg?v=0",
    );
  });

  it("refreshes metadata, or shows why it can't", async () => {
    vi.mocked(api.refreshMetadata).mockResolvedValueOnce(undefined);
    const { unmount } = render(() => (
      <DetailsPanel game={makeGame({ sourceGameId: "1145360" })} onClose={vi.fn<() => void>()} />
    ));
    await chooseManage("Refresh metadata");
    await waitFor(() => expect(api.refreshMetadata).toHaveBeenCalledWith("g1"));
    await waitFor(() =>
      expect(store.toasts().map((t) => t.message)).toContain("Refreshing metadata…"),
    );
    unmount();
    // Manual games have the button too; without IGDB the core explains what is missing.
    const reason = "Add IGDB credentials in Settings → Metadata to get metadata for this game.";
    vi.mocked(api.refreshMetadata).mockRejectedValueOnce(reason);
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    await chooseManage("Refresh metadata");
    await waitFor(() => expect(screen.getByText(reason)).toBeTruthy());
  });

  it("refetches artwork and toasts, or toasts the error", async () => {
    vi.mocked(api.refetchArtwork).mockResolvedValueOnce(undefined);
    render(() => <DetailsPanel game={makeGame()} onClose={vi.fn<() => void>()} />);
    await chooseManage("Refetch artwork");
    await waitFor(() => expect(api.refetchArtwork).toHaveBeenCalledWith("g1"));
    await waitFor(() =>
      expect(store.toasts().map((t) => t.message)).toContain("Fetching artwork…"),
    );
    vi.mocked(api.refetchArtwork).mockRejectedValueOnce(
      "Add a SteamGridDB API key in the settings first.",
    );
    await chooseManage("Refetch artwork");
    await waitFor(() =>
      expect(store.toasts().map((t) => t.message)).toContain(
        "Add a SteamGridDB API key in the settings first.",
      ),
    );
  });

  it("offers Open manual only when a manual is set", async () => {
    vi.mocked(api.openManual).mockResolvedValue(undefined);
    const { unmount } = render(() => (
      <DetailsPanel game={makeGame({ manual: null })} onClose={vi.fn<() => void>()} />
    ));
    const menu = await openMore();
    expect(within(menu).queryByRole("menuitem", { name: "Open manual" })).toBeNull();
    unmount();
    render(() => (
      <DetailsPanel
        game={makeGame({ manual: "https://example.org/manual.pdf", version: "1.4.2" })}
        onClose={vi.fn<() => void>()}
      />
    ));
    expect(screen.getByText("1.4.2")).toBeTruthy();
    await chooseMore("Open manual");
    await waitFor(() => expect(api.openManual).toHaveBeenCalledWith("g1"));
  });

  it("shows the failure of Open manual in the panel", async () => {
    vi.mocked(api.openManual).mockRejectedValue("The manual was not found: x.pdf");
    render(() => (
      <DetailsPanel game={makeGame({ manual: "x.pdf" })} onClose={vi.fn<() => void>()} />
    ));
    await chooseMore("Open manual");
    expect(await screen.findByRole("alert")).toHaveTextContent("The manual was not found");
  });

  it("opens the install folder from the More menu when it is known", async () => {
    vi.mocked(api.openInstallFolder).mockResolvedValue(undefined);
    const { unmount } = render(() => (
      <DetailsPanel game={makeGame({ installDir: null })} onClose={vi.fn<() => void>()} />
    ));
    const menu = await openMore();
    expect(within(menu).queryByRole("menuitem", { name: "Open install folder" })).toBeNull();
    unmount();
    render(() => (
      <DetailsPanel
        game={makeGame({ installDir: "C:\\Games\\Hades" })}
        onClose={vi.fn<() => void>()}
      />
    ));
    await chooseMore("Open install folder");
    await waitFor(() => expect(api.openInstallFolder).toHaveBeenCalledWith("g1"));
  });
});
