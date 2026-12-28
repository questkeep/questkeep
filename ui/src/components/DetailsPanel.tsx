import AppWindow from "@lucide/solid/icons/app-window";
import ArrowUpToLine from "@lucide/solid/icons/arrow-up-to-line";
import Gamepad from "@lucide/solid/icons/gamepad-2";
import ActivityIcon from "@lucide/solid/icons/activity";
import Combine from "@lucide/solid/icons/combine";
import BookOpen from "@lucide/solid/icons/book-open";
import Hash from "@lucide/solid/icons/hash";
import Link from "@lucide/solid/icons/link";
import SquareTerminal from "@lucide/solid/icons/square-terminal";
import EyeOff from "@lucide/solid/icons/eye-off";
import Eye from "@lucide/solid/icons/eye";
import ExternalLink from "@lucide/solid/icons/external-link";
import FolderOpen from "@lucide/solid/icons/folder-open";
import Newspaper from "@lucide/solid/icons/newspaper";
import Clock from "@lucide/solid/icons/clock";
import ImageDown from "@lucide/solid/icons/image-down";
import PackageMinus from "@lucide/solid/icons/package-minus";
import Pencil from "@lucide/solid/icons/pencil";
import Play from "@lucide/solid/icons/play";
import RefreshCw from "@lucide/solid/icons/refresh-cw";
import Star from "@lucide/solid/icons/star";
import Tag from "@lucide/solid/icons/tag";
import Trash from "@lucide/solid/icons/trash";
import Unlink from "@lucide/solid/icons/link-broken";
import { createEffect, createMemo, createSignal, onSettled, Show } from "solid-js";
import { createResource } from "../lib/resource";
import type { Game } from "../bindings/Game";
import type { GameCopy } from "../bindings/GameCopy";
import {
  installGame,
  launchGame,
  openInstallFolder,
  openManual,
  openLauncherPage,
  preferCopy,
  refetchArtwork,
  refreshMetadata,
  removeGame,
  separateCopy,
  uninstallGame,
  updateGame,
} from "../lib/actions";
import { copiesOf, launcherPageCopies, playCopy } from "../lib/copies";
import { splitCopyLinks } from "../lib/gamePage";
import { releaseYear } from "../lib/format";
import {
  gameAchievements,
  gameActivity,
  gameLinks,
  gameNews,
  gamePlayerCount,
  launchProfiles,
} from "../lib/api";
import { errorMessage } from "../lib/errors";
import { translator } from "../i18n";
import { shellCommon } from "../i18n/shellCommon";
import { hasStoreCopy } from "../lib/removal";
import { gamePage } from "../i18n/gamePage";
import { gameSections } from "../i18n/gameSections";
import { shellMenus } from "../i18n/shellMenus";
import { store } from "../lib/store";
import { CombinePicker } from "./CombinePicker";
import { PanelHeader, type PanelPin } from "./PanelHeader";
import { GameLinks } from "./GameLinks";
import {
  AchievementsCard,
  ActivityCard,
  NewsCard,
  ScoresCard,
  TimeToBeatCard,
} from "./GameSections";
import { ConfirmDialog } from "./ConfirmDialog";
import { Cover } from "./Cover";
import { gameSessions } from "../i18n/gameSessions";
import { SessionsDialog } from "./SessionsDialog";
import { RecentActivityCard } from "./RecentActivityCard";
import { activity as activityDict } from "../i18n/activity";
import { EditGameDialog } from "./EditGameDialog";
import { extensionEntries } from "./ExtensionIcon";
import { manageEntry, showInEntries } from "./gameMenuParts";
import { shortcutMenuEntry } from "./shortcutMenu";
import { TrailerCard } from "./TrailerCard";
import { Menu, type MenuEntry } from "./Menu";
import type { PopoverAnchor } from "./Popover";
import { openLink } from "./settings/openLink";
import { SourceIcon } from "./SourceIcon";
import { AboutCard } from "./details/AboutCard";
import { ActionRow } from "./details/ActionRow";
import { label } from "./details/copyName";
import { FactsCard } from "./details/FactsCard";
import { GameLogo } from "./details/GameLogo";
import { HeroBackdrop } from "./details/HeroBackdrop";
import { LibraryCard } from "./details/LibraryCard";
import { afterUpdate } from "../lib/afterUpdate";

const tr = translator(gamePage);
const trCommon = translator(shellCommon);
const trSessions = translator(gameSessions);
const trSections = translator(gameSections);
const trMenus = translator(shellMenus);
const trActivity = translator(activityDict);

interface DetailsPanelProps {
  game: Game;
  /** Shown beside the library instead of overlaying it. */
  split?: boolean;
  /**
   * "panel" (default): the side panel / flyout with a close button. "page": the full-size page
   * of the details view, which is always shown, so it has no close button.
   */
  variant?: "panel" | "page";
  /** Panel only: docked, floating by choice, or floating because the window is narrow. */
  pin?: PanelPin;
  onClose: () => void;
}

/** Opens a popup under `button`, or closes it when it is open. */
function toggleAnchored(
  current: () => PopoverAnchor | null,
  set: (anchor: PopoverAnchor | null) => void,
  button: HTMLButtonElement | undefined,
  align: "start" | "end",
) {
  const rect = button?.getBoundingClientRect();
  if (rect) set(current() ? null : { rect, align });
}

type Confirming = "uninstall" | "remove" | null;

/** A Play menu entry's icon: its store, or a play symbol for an executable profile. */
const icon = (source: string | null) => () =>
  source ? <SourceIcon source={source} /> : <Play class="icon" aria-hidden="true" />;

/**
 * A game's page: art, cover, title and the action row on top, then cards (about, details,
 * library). Favorite, hidden and categories change in place; name, cover and launch options
 * in the Edit dialog; rare actions sit in the "More" menu.
 */
export function DetailsPanel(props: DetailsPanelProps) {
  const [error, setError] = createSignal<string | null>(null);
  const [editing, setEditing] = createSignal<"general" | "launch" | null>(null);
  const [confirming, setConfirming] = createSignal<Confirming>(null);
  const [heroFailed, setHeroFailed] = createSignal(false);

  const [storeMenu, setStoreMenu] = createSignal<PopoverAnchor | null>(null);
  const [moreMenu, setMoreMenu] = createSignal<PopoverAnchor | null>(null);
  /** The copy menu of the game ID row: the ID, the start link or the start command. */
  const [idMenu, setIdMenu] = createSignal<PopoverAnchor | null>(null);
  const [copyMenu, setCopyMenu] = createSignal<{ copy: GameCopy; anchor: PopoverAnchor } | null>(
    null,
  );
  const [combining, setCombining] = createSignal<PopoverAnchor | null>(null);
  const [editingSessions, setEditingSessions] = createSignal(false);
  /** Favorite, Hide and Edit live in the "…" menu: beside the stats they would wrap alone. */
  const [compactTools, setCompactTools] = createSignal(false);
  let storeMenuButton: HTMLButtonElement | undefined;
  let moreButton: HTMLButtonElement | undefined;
  let idButton: HTMLButtonElement | undefined;

  async function copyLink(kind: "id" | "url" | "command") {
    try {
      const links = await gameLinks(props.game.id);
      await navigator.clipboard.writeText(links[kind]);
      store.pushToast("info", tr("copied"));
    } catch (failure) {
      store.pushToast("error", errorMessage(failure));
    }
  }

  const idEntries = (): MenuEntry[] => [
    {
      label: tr("copyId"),
      icon: () => <Hash class="icon" aria-hidden="true" />,
      onSelect: () => void copyLink("id"),
    },
    {
      label: tr("copyLink"),
      icon: () => <Link class="icon" aria-hidden="true" />,
      onSelect: () => void copyLink("url"),
    },
    {
      label: tr("copyCommand"),
      icon: () => <SquareTerminal class="icon" aria-hidden="true" />,
      onSelect: () => void copyLink("command"),
    },
  ];
  const copyButtons = new Map<string, HTMLButtonElement>();

  const running = () => store.isRunning(props.game.id);
  const copies = () => copiesOf(props.game);
  const linkSplit = () => splitCopyLinks(props.game.links, copies(), label);
  const combined = () => copies().length > 1;
  // Uninstall acts on the copy Play starts.
  const uninstallCopy = () => {
    const copy = playCopy(props.game);
    return copy?.installed ? copy : undefined;
  };
  const canUninstall = () => {
    const copy = uninstallCopy();
    return (
      copy !== undefined &&
      copy.sourceGameId !== null &&
      store.providers().some((p) => p.id === copy.source && p.canUninstall)
    );
  };
  const uninstallLabel = () => {
    const copy = uninstallCopy();
    return copy ? label(copy) : "";
  };
  const isPage = () => props.variant === "page";
  const heroUrl = () => (heroFailed() ? null : store.backgroundUrl(props.game));
  let detailsRoot: HTMLElement | undefined;

  const live = <T,>(load: (id: string) => Promise<T>) =>
    createResource(
      () => props.game.id,
      (id) =>
        Promise.resolve()
          .then(() => load(id))
          .catch(() => null),
    )[0];
  const players = live(gamePlayerCount);
  const news = live(gameNews);
  const achievements = live(gameAchievements);
  // Reloaded when a session ends (playtime changes).
  // The key is a string: a fresh game object with the same values loads nothing again.
  const [activity] = createResource(
    () => `${props.game.id}:${props.game.playtimeSeconds}`,
    () =>
      Promise.resolve()
        .then(() => gameActivity(props.game.id))
        .catch(() => null),
  );
  // Launch profiles for the Play menu; loaded again after the Edit dialog closes.
  const [profilesVersion, setProfilesVersion] = createSignal(0);
  const [profiles] = createResource(
    () => `${props.game.id}:${profilesVersion()}`,
    () =>
      Promise.resolve()
        .then(() => launchProfiles(props.game.id))
        .catch(() => null),
  );
  const playProfile = () => {
    const list = profiles();
    return list?.profiles.find((p) => p.id === list.playId) ?? null;
  };
  // The default profile's store copy may not be installed: Play offers to install it then.
  const playable = () => props.game.installed && (playProfile()?.installed ?? true);
  const subtitle = () =>
    [props.game.developers[0], releaseYear(props.game.releaseDate)]
      .filter((part) => part !== undefined && part !== null && part !== "")
      .join(" · ");

  // A memo, so list refreshes (a new game object with the same id, every few seconds while covers
  // download) don't count as switching games and close open dialogs and menus.
  const gameId = createMemo(() => props.game.id);
  createEffect(
    gameId,
    () => {
      setError(null);
      setEditing(null);
      setConfirming(null);
      setMoreMenu(null);
      setCopyMenu(null);
      setCombining(null);
      setEditingSessions(false);
      setHeroFailed(false);
    },
    { defer: true },
  );

  function onKey(event: KeyboardEvent) {
    if (event.key === "F2" && !editing()) {
      event.preventDefault();
      setEditing("general");
    }
  }

  onSettled(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  async function run(work: () => Promise<string | null>) {
    setError(null);
    const failure = await work();
    if (failure) setError(failure);
  }

  /** Play with a launch profile, or install a store's copy (the menu next to Play). */
  const storeEntries = (): MenuEntry[] => {
    const list = profiles();
    const played: MenuEntry[] = list
      ? list.profiles
          .filter((profile) => profile.installed)
          .map((profile) => ({
            label: profile.name,
            icon: icon(profile.source),
            hint: profile.id === list.playId ? tr("default") : undefined,
            disabled: running(),
            onSelect: () => void run(() => launchGame(props.game.id, null, profile.id)),
          }))
      : copies()
          .filter((copy) => copy.installed)
          .map((copy) => ({
            label: tr(props.game.kind === "app" ? "startWith" : "playWith", {
              store: label(copy),
            }),
            icon: icon(copy.source),
            hint: copy.id === playCopy(props.game)?.id ? tr("default") : undefined,
            disabled: running(),
            onSelect: () => void run(() => launchGame(props.game.id, copy.id)),
          }));
    const installs: MenuEntry[] = copies()
      .filter((copy) => !copy.installed)
      .map((copy) => ({
        label: tr("installWith", { store: label(copy) }),
        icon: icon(copy.source),
        onSelect: () => void install(copy.id),
      }));
    return [
      { kind: "heading", label: tr(props.game.kind === "app" ? "start" : "play") },
      ...played,
      ...(installs.length > 0 ? [{ kind: "separator" } as const, ...installs] : []),
      { kind: "separator" },
      { label: tr("editProfiles"), onSelect: () => setEditing("launch") },
    ];
  };

  /** Favorite, Hide and Edit when their buttons are folded away. */
  const foldedEntries = (): MenuEntry[] =>
    compactTools()
      ? [
          {
            label: props.game.favorite ? trMenus("removeFromFavorites") : trMenus("addToFavorites"),
            icon: () => <Star class="icon" aria-hidden="true" />,
            onSelect: () =>
              void run(() => updateGame(props.game.id, { favorite: !props.game.favorite })),
          },
          {
            label: props.game.hidden ? trMenus("unhide") : trMenus("hide"),
            icon: () =>
              props.game.hidden ? (
                <Eye class="icon" aria-hidden="true" />
              ) : (
                <EyeOff class="icon" aria-hidden="true" />
              ),
            onSelect: () =>
              void run(() => updateGame(props.game.id, { hidden: !props.game.hidden })),
          },
          {
            label: trMenus("edit"),
            icon: () => <Pencil class="icon" aria-hidden="true" />,
            hint: "F2",
            onSelect: () => setEditing("general"),
          },
        ]
      : [];

  /** Rarely used actions, in the "Manage" submenu. */
  const manageEntries = (): MenuEntry[] => [
    {
      label: tr("refreshMetadata"),
      icon: () => <RefreshCw class="icon" aria-hidden="true" />,
      onSelect: () => void refreshGameMetadata(),
    },
    {
      label: tr("refetchArtwork"),
      icon: () => <ImageDown class="icon" aria-hidden="true" />,
      onSelect: () => void refetchGameArtwork(),
    },
    { kind: "separator" },
    {
      label: trSessions("edit"),
      icon: () => <Clock class="icon" aria-hidden="true" />,
      onSelect: () => setEditingSessions(true),
    },
    {
      label: trActivity("activityEllipsis"),
      icon: () => <ActivityIcon class="icon" aria-hidden="true" />,
      onSelect: () => store.openActivityDrawer(props.game),
    },
    { kind: "separator" },
    {
      label: tr("combine"),
      icon: () => <Combine class="icon" aria-hidden="true" />,
      // The menu closes first; open the picker where the menu button is.
      onSelect: () => afterUpdate(() => toggleAnchored(combining, setCombining, moreButton, "end")),
    },
    {
      label: props.game.kind === "app" ? trMenus("markAsGame") : trMenus("markAsApp"),
      icon: () =>
        props.game.kind === "app" ? (
          <Gamepad class="icon" aria-hidden="true" />
        ) : (
          <AppWindow class="icon" aria-hidden="true" />
        ),
      onSelect: () =>
        void run(() =>
          updateGame(props.game.id, { kind: props.game.kind === "app" ? "game" : "app" }),
        ),
    },
  ];

  // The order every game menu shares (see gameMenuParts). Play, the completion status and (in a
  // wide window) Favorite, Hide and Edit are buttons on the page, so they're left out here.
  const moreEntries = (): MenuEntry[] => [
    ...foldedEntries(),
    {
      kind: "submenu",
      label: tr("categories"),
      icon: () => <Tag class="icon" aria-hidden="true" />,
      entries: categoryEntries,
    },
    { kind: "separator" },
    ...(props.game.installDir === null
      ? []
      : [
          {
            label: tr("openInstallFolder"),
            icon: () => <FolderOpen class="icon" aria-hidden="true" />,
            onSelect: () => void run(() => openInstallFolder(props.game.id)),
          },
        ]),
    ...(props.game.manual
      ? [
          {
            label: tr("openManual"),
            icon: () => <BookOpen class="icon" aria-hidden="true" />,
            onSelect: () => void run(() => openManual(props.game.id)),
          },
        ]
      : []),
    ...showInEntries(
      launcherPageCopies(props.game, store.providers()),
      label,
      (copy) => void run(() => openLauncherPage(props.game.id, copy.id)),
    ),
    shortcutMenuEntry(() => [props.game.id]),
    ...newsEntries(),
    ...copySubmenus(),
    { kind: "separator" },
    ...extensionEntries("gameMore", { game: props.game, games: [props.game] }),
    manageEntry(manageEntries),
    { kind: "separator" },
    ...(canUninstall()
      ? [
          {
            label: tr("uninstall"),
            icon: () => <PackageMinus class="icon" aria-hidden="true" />,
            danger: true,
            onSelect: () => setConfirming("uninstall"),
          },
        ]
      : []),
    {
      label: tr("removeFromLibrary"),
      icon: () => <Trash class="icon" aria-hidden="true" />,
      danger: true,
      onSelect: () => setConfirming("remove"),
    },
  ];

  // What the cards offer, also in the "More" menu: the Library card's categories and store copies,
  // the News card's link (the Details card's sessions link is "Edit sessions" above).
  const categoryEntries = (): MenuEntry[] =>
    store.categories().length === 0
      ? [{ label: trMenus("noCategories"), disabled: true, onSelect: () => undefined }]
      : store.categories().map((category) => {
          const has = chosenCategories().includes(category.id);
          return {
            label: category.name,
            checked: has,
            keepOpen: true,
            // Saved when the menu closes: in a category's filter the game would vanish at once.
            onSelect: () =>
              setPendingCategories(
                has
                  ? chosenCategories().filter((id) => id !== category.id)
                  : [...chosenCategories(), category.id],
              ),
          };
        });
  const [pendingCategories, setPendingCategories] = createSignal<string[] | null>(null);
  const chosenCategories = () => pendingCategories() ?? props.game.categories;
  function saveCategories() {
    const chosen = pendingCategories();
    setPendingCategories(null);
    const before = props.game.categories;
    if (chosen && (chosen.length !== before.length || chosen.some((id) => !before.includes(id)))) {
      void store.setGameCategories(props.game.id, chosen);
    }
  }

  const newsEntries = (): MenuEntry[] => {
    const all = news();
    const url = all && all.items.length > 0 ? all.allUrl : null;
    return url
      ? [
          {
            label: trSections("openAllNews"),
            icon: () => <Newspaper class="icon" aria-hidden="true" />,
            onSelect: () => void openLink(url),
          },
        ]
      : [];
  };

  /** A combined game's copies, each with what its row in the Library card offers. */
  const copySubmenus = (): MenuEntry[] =>
    combined()
      ? [
          { kind: "separator" },
          { kind: "heading", label: tr("stores") },
          ...copies().map((copy, index): MenuEntry => ({
            kind: "submenu",
            label: label(copy),
            icon: () => <SourceIcon source={copy.source} />,
            hint: index === 0 ? tr("preferred") : undefined,
            // "Show in" is in the menu already.
            entries: () => copyEntries(copy, false),
          })),
        ]
      : [];

  const showInLauncher = (copy: GameCopy): MenuEntry => ({
    label: tr("showIn", { store: label(copy) }),
    icon: () => <ExternalLink class="icon" aria-hidden="true" />,
    onSelect: () => void run(() => openLauncherPage(props.game.id, copy.id)),
  });

  const copyEntries = (copy: GameCopy, withLauncher = true): MenuEntry[] => [
    ...(copy.id === copies()[0]?.id
      ? []
      : [
          {
            label: tr("playThisFirst"),
            icon: () => <ArrowUpToLine class="icon" aria-hidden="true" />,
            onSelect: () => void run(() => preferCopy(copy.id)),
          },
        ]),
    {
      label: tr("separate"),
      hint: tr("separateHint"),
      icon: () => <Unlink class="icon" aria-hidden="true" />,
      onSelect: () => void run(() => separateCopy(copy.id)),
    },
    ...(withLauncher
      ? launcherPageCopies(props.game, store.providers())
          .filter((c) => c.id === copy.id)
          .map(showInLauncher)
      : []),
  ];

  async function install(copyId: string | null = null) {
    setError(null);
    const failure = await installGame(props.game.id, copyId);
    if (failure) setError(failure);
    else store.pushToast("info", tr("installHanded"));
  }

  async function uninstall() {
    setError(null);
    const failure = await uninstallGame(props.game.id, uninstallCopy()?.id ?? null);
    if (failure) setError(failure);
    else store.pushToast("info", tr("uninstallHanded"));
  }

  /** Store games ask their store (then IGDB); others only IGDB, which the core may refuse. */
  async function refreshGameMetadata() {
    setError(null);
    const failure = await refreshMetadata(props.game.id);
    if (failure) setError(failure);
    else store.pushToast("info", tr("refreshing"));
  }

  async function refetchGameArtwork() {
    const failure = await refetchArtwork(props.game.id);
    if (failure) store.pushToast("error", failure);
    else store.pushToast("info", tr("fetchingArtwork"));
  }

  return (
    <aside
      ref={(el) => (detailsRoot = el)}
      class={[
        "details",
        {
          "details--split": props.split === true,
          "details--page": isPage(),
        },
      ]}
      aria-label={tr("gameDetails")}
    >
      <Show when={!isPage()}>
        <PanelHeader pin={props.pin ?? null} onClose={props.onClose} overlay />
      </Show>

      <div class="details__scroll">
        <HeroBackdrop
          game={props.game}
          src={heroUrl()}
          players={players()}
          onError={() => setHeroFailed(true)}
        />

        <div class="details__head details__head--overlap">
          <div class="details__cover">
            <Cover game={props.game} />
          </div>
          <div class="details__intro">
            <GameLogo game={props.game} root={() => detailsRoot} />
            <Show when={subtitle()}>
              <p class="details__subtitle">{subtitle()}</p>
            </Show>
            <ActionRow
              game={props.game}
              players={players()}
              playable={playable()}
              running={running()}
              hasPlayMenu={combined() || (profiles()?.profiles.length ?? 0) > 1}
              onPlay={() => void run(() => launchGame(props.game.id))}
              onInstall={() =>
                void install(props.game.installed ? (playProfile()?.copyId ?? null) : null)
              }
              storeMenuOpen={storeMenu() !== null}
              moreMenuOpen={moreMenu() !== null}
              onToggleStoreMenu={(button) => toggleAnchored(storeMenu, setStoreMenu, button, "end")}
              onToggleMoreMenu={(button) => toggleAnchored(moreMenu, setMoreMenu, button, "end")}
              onStoreMenuButton={(button) => (storeMenuButton = button)}
              onMoreButton={(button) => (moreButton = button)}
              compactTools={compactTools()}
              onCompactTools={setCompactTools}
              onEdit={() => setEditing("general")}
              run={run}
            />
          </div>
        </div>

        <GameLinks links={linkSplit().main} others={linkSplit().others} />

        <Show when={error()}>
          <p class="error-text details__error" role="alert">
            {error()}
          </p>
        </Show>

        <div class="details__cards">
          <div class="details__col details__col--wide">
            <AboutCard game={props.game} />
            <TrailerCard gameId={props.game.id} order={2} poster={heroUrl()} />
            <NewsCard news={news()} />
            <FactsCard
              game={props.game}
              idMenuOpen={idMenu() !== null}
              onToggleIdMenu={(anchor) => setIdMenu(idMenu() ? null : anchor)}
              onIdButton={(button) => (idButton = button)}
              onEditSessions={() => setEditingSessions(true)}
            />
          </div>
          <div class="details__col details__col--side">
            <ScoresCard game={props.game} />
            <TimeToBeatCard game={props.game} />
            <AchievementsCard achievements={achievements()} />
            <ActivityCard activity={activity()} />
            <LibraryCard
              game={props.game}
              openCopyId={copyMenu()?.copy.id ?? null}
              onToggleCopyMenu={(copy, anchor) =>
                setCopyMenu(copyMenu()?.copy.id === copy.id ? null : { copy, anchor })
              }
              onCopyButton={(copyId, button) => copyButtons.set(copyId, button)}
            />
            <RecentActivityCard game={props.game} />
          </div>
        </div>
      </div>

      <Show when={storeMenu()}>
        {(anchor) => (
          <Menu
            anchor={anchor()}
            label={tr("stores")}
            inside={() => [storeMenuButton]}
            onClose={(returnFocus) => {
              setStoreMenu(null);
              if (returnFocus) storeMenuButton?.focus();
            }}
            entries={storeEntries()}
          />
        )}
      </Show>
      <Show when={moreMenu()}>
        {(anchor) => (
          <Menu
            anchor={anchor()}
            label={tr("moreActions")}
            inside={() => [moreButton]}
            onClose={(returnFocus) => {
              saveCategories();
              setMoreMenu(null);
              if (returnFocus) moreButton?.focus();
            }}
            entries={moreEntries()}
          />
        )}
      </Show>
      <Show when={idMenu()}>
        {(anchor) => (
          <Menu
            anchor={anchor()}
            label={tr("copyGameId")}
            inside={() => [idButton]}
            onClose={(returnFocus) => {
              setIdMenu(null);
              if (returnFocus) idButton?.focus();
            }}
            entries={idEntries()}
          />
        )}
      </Show>
      <Show when={copyMenu()}>
        {(open) => (
          <Menu
            anchor={open().anchor}
            label={tr("actionsOf", { name: label(open().copy) })}
            inside={() => [copyButtons.get(open().copy.id)]}
            onClose={(returnFocus) => {
              const button = copyButtons.get(open().copy.id);
              setCopyMenu(null);
              if (returnFocus) button?.focus();
            }}
            entries={copyEntries(open().copy)}
          />
        )}
      </Show>
      <Show when={combining()}>
        {(anchor) => (
          <CombinePicker
            game={props.game}
            anchor={anchor()}
            inside={() => [moreButton]}
            onPick={(other) => {
              setCombining(null);
              store.openCombine([props.game.id, other.id]);
            }}
            onClose={(returnFocus) => {
              setCombining(null);
              if (returnFocus) moreButton?.focus();
            }}
          />
        )}
      </Show>

      <Show when={editingSessions()}>
        <SessionsDialog game={props.game} onClose={() => setEditingSessions(false)} />
      </Show>
      <Show when={editing()}>
        {(section) => (
          <EditGameDialog
            game={props.game}
            section={section()}
            onClose={() => {
              setEditing(null);
              setProfilesVersion((v) => v + 1);
            }}
          />
        )}
      </Show>
      <Show when={confirming() === "uninstall"}>
        <ConfirmDialog
          title={tr("uninstallTitle")}
          message={
            combined() && uninstallCopy()
              ? tr("uninstallMessageFrom", {
                  name: props.game.name,
                  store: uninstallLabel(),
                })
              : tr("uninstallMessage", { name: props.game.name })
          }
          confirmLabel={tr("uninstallLabel")}
          onConfirm={() => void uninstall()}
          onClose={() => setConfirming(null)}
        />
      </Show>
      <Show when={confirming() === "remove"}>
        <ConfirmDialog
          title={tr("removeTitle")}
          message={tr("removeMessage", { name: props.game.name })}
          confirmLabel={tr("removeLabel")}
          option={hasStoreCopy([props.game]) ? trCommon("dontImportAgain") : undefined}
          onConfirm={(exclude) => void run(() => removeGame(props.game.id, exclude))}
          onClose={() => setConfirming(null)}
        />
      </Show>
    </aside>
  );
}
