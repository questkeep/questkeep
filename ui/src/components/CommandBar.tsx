import Bell from "@lucide/solid/icons/bell";
import ChartColumn from "@lucide/solid/icons/chart-column";
import Compass from "@lucide/solid/icons/compass";
import Dices from "@lucide/solid/icons/dices";
import Download from "@lucide/solid/icons/download";
import House from "@lucide/solid/icons/house";
import Play from "@lucide/solid/icons/play";
import Puzzle from "@lucide/solid/icons/puzzle";
import ScrollText from "@lucide/solid/icons/scroll-text";
import Search from "@lucide/solid/icons/search";
import SettingsIcon from "@lucide/solid/icons/settings";
import { createSignal, For, onCleanup, onSettled, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import type { GameListItem } from "../bindings/GameListItem";
import { translator } from "../i18n";
import { librarySidebar } from "../i18n/librarySidebar";
import { randomGame } from "../i18n/randomGame";
import { shellCommandBar } from "../i18n/shellCommandBar";
import { shellTitleBar } from "../i18n/shellTitleBar";
import { scriptsText } from "../i18n/scripts";
import { shellNotifications } from "../i18n/shellNotifications";
import { installWithToast, launchWithToast } from "../lib/actions";
import { createGameActions, runAction } from "../lib/gameActions";
import * as api from "../lib/api";
import {
  flattenMenu,
  matchCommands,
  PATH_SEPARATOR,
  rankMatches,
  splitMatch,
  type AppCommand,
} from "../lib/commandBar";
import { pages } from "../lib/extensions/registry";
import { sidebarSections } from "../lib/sidebarKnown";
import { isPageId, pageKeyOf } from "../lib/sidebarPages";
import { primaryAction } from "../lib/primaryAction";
import { defaultQuery } from "../lib/query";
import { store } from "../lib/store";
import { shownName } from "../lib/views";
import { GameIcon } from "./GameIcon";
import type { MenuEntry } from "./Menu";
import { settingsDestinations } from "./settings/SettingsPage";
import { sourceName, SourceIcon } from "./SourceIcon";
import { ViewIcon } from "./ViewIcon";
import { ariaBool } from "../lib/ariaBool";

const tr = translator(shellCommandBar);
const trNotes = translator(shellNotifications);
const trScripts = translator(scriptsText);
const trSidebar = translator(librarySidebar);
const trTitleBar = translator(shellTitleBar);
const trRandom = translator(randomGame);

const lucide = (Icon: typeof House) => () => <Icon class="icon" aria-hidden="true" />;

/** A command that opens a page ("Go to Statistics"). */
const goTo = (id: string, name: string, run: () => void, icon?: () => JSX.Element) => ({
  id,
  label: tr("goTo", { name }),
  icon,
  run,
});

/** Home, Statistics and plugin pages, under the names the sidebar shows (the user may rename them). */
function pageCommands(): AppCommand[] {
  const names = new Map(
    sidebarSections().flatMap((section) =>
      section.views
        .filter((view) => isPageId(view.id))
        .map((view) => [pageKeyOf(view.id), view.name] as const),
    ),
  );
  const named = (key: string, fallback: string) => names.get(key) ?? fallback;
  return [
    ...(store.showStartPage()
      ? [goTo("home", named("home", trSidebar("home")), () => store.showHome(), lucide(House))]
      : []),
    ...(store.showStatisticsPage()
      ? [
          goTo(
            "statistics",
            named("statistics", trSidebar("statistics")),
            () => store.showStatistics(),
            lucide(ChartColumn),
          ),
        ]
      : []),
    ...pages().map((entry) =>
      goTo(
        `page.${entry.key}`,
        named(entry.key, entry.page.title),
        () => store.showPluginPage(entry.key),
        lucide(Puzzle),
      ),
    ),
  ];
}

/** Pages, saved views and plugin pages to go to, and the settings pages. */
function navigationCommands(): AppCommand[] {
  const settings = trTitleBar("settings");
  return [
    ...pageCommands(),
    goTo("explore", trSidebar("explore"), () => store.openExplore(), lucide(Compass)),
    ...store.sections().flatMap((section) =>
      section.views.map((view) => {
        const icon = view.icon;
        return goTo(
          `view.${view.id}`,
          shownName(view),
          () => store.selectView(view.id),
          () => <ViewIcon name={icon} />,
        );
      }),
    ),
    ...settingsDestinations().map((destination) => ({
      id: `settings.${destination.id}`,
      label: [settings, ...destination.path].join(PATH_SEPARATOR),
      icon: lucide(SettingsIcon),
      run: () => store.showSettingsSection(destination.id),
    })),
  ];
}

const DEBOUNCE_MS = 80;
const RECENT_COUNT = 5;

const optionId = (index: number) => `command-result-${index}`;

/** What the app's Ctrl+K shortcut needs; `text` opens the bar on a search (a link). */
export interface CommandBarHandle {
  focus: (text?: string) => void;
}

/**
 * "Find a game…" in the title bar (Ctrl+K). Finds any game, whichever view is open: arrows
 * select, Enter opens the game's page, Ctrl+Enter (or the button) plays or installs it.
 */
export function CommandBar(props: {
  ref?: (handle: CommandBarHandle) => void;
  /** Focus the input when shown (the popup of a narrow title bar). */
  autoFocus?: boolean;
  /** The bar was closed (Escape, a pick or a click elsewhere). */
  onDismiss?: () => void;
  /** The Questkeep menu, whose entries are commands too ("Sync › Steam"). */
  appMenu?: () => MenuEntry[];
}) {
  const [open, setOpen] = createSignal(false);
  const [text, setText] = createSignal("");
  const [results, setResults] = createSignal<GameListItem[]>([]);
  const [selected, setSelected] = createSignal(0);
  // "Run: …" for the action scripts of the selected game.
  const actions = createGameActions(() => store.selectedItem()?.id ?? null);
  const allCommands = (): AppCommand[] => {
    const game = store.selectedItem();
    return [
      ...navigationCommands(),
      {
        id: "random",
        label: trRandom("pick"),
        keywords: "dice surprise shuffle",
        icon: lucide(Dices),
        run: () => store.setRandomOpen(true),
      },
      ...flattenMenu(props.appMenu?.() ?? []),
      {
        id: "notifications",
        label: trNotes("showNotifications"),
        hint: "Ctrl+Shift+N",
        icon: lucide(Bell),
        run: () => store.showNotifications(),
      },
      ...(game
        ? actions().map((script): AppCommand => ({
            id: `script.${script.id}`,
            label: trScripts("runAction", { name: script.name }),
            icon: lucide(ScrollText),
            run: () => void runAction(script, game.id),
          }))
        : []),
    ];
  };
  const commands = () => matchCommands(allCommands(), text());
  /** Games first, then commands: one list for the arrow keys. */
  const total = () => results().length + commands().length;
  let input: HTMLInputElement | undefined;
  let root: HTMLDivElement | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;

  props.ref?.({
    focus: (value) => {
      input?.focus();
      if (value === undefined) {
        show();
        return;
      }
      setText(value);
      setOpen(true);
      void load(value);
    },
  });

  onSettled(() => {
    if (props.autoFocus) input?.focus();
  });

  async function load(value: string) {
    const current = ++seq;
    const search = value.trim();
    try {
      const games = search
        ? rankMatches(
            await api.listGames({ ...defaultQuery(), search, hidden: "all", kind: "both" }),
            search,
          )
        : await api.listGames({
            ...defaultQuery(),
            played: "played",
            kind: "both",
            sort: "lastPlayed",
            descending: true,
            limit: RECENT_COUNT,
          });
      if (current !== seq) return;
      setResults(games);
      setSelected(0);
    } catch {
      if (current === seq) setResults([]);
    }
  }

  function show() {
    if (open()) return;
    setOpen(true);
    void load(text());
    // The Open launcher entries of the Questkeep menu.
    void store.loadLaunchers();
  }

  function close() {
    clearTimeout(timer);
    setOpen(false);
    setText("");
    setResults([]);
    input?.blur();
    props.onDismiss?.();
  }

  function onPointerDown(event: PointerEvent) {
    if (open() && event.target instanceof Node && !root?.contains(event.target)) {
      setOpen(false);
      setText("");
      props.onDismiss?.();
    }
  }
  document.addEventListener("pointerdown", onPointerDown);
  onCleanup(() => {
    document.removeEventListener("pointerdown", onPointerDown);
    clearTimeout(timer);
  });

  function run(game: GameListItem | undefined, act: boolean) {
    if (!game) return;
    close();
    if (!act) {
      store.openGamePage(game);
      return;
    }
    const action = primaryAction(game, store.isRunning(game.id));
    if (action === "install") void installWithToast(game.id);
    else if (action === "play") void launchWithToast(game.id);
    else store.openGamePage(game);
  }

  function runCommand(command: AppCommand) {
    close();
    command.run();
  }

  function onKeyDown(event: KeyboardEvent) {
    const count = total();
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (count === 0) return;
      const step = event.key === "ArrowDown" ? 1 : -1;
      setSelected((i) => (i + step + count) % count);
    } else if (event.key === "Enter") {
      event.preventDefault();
      const command = commands()[selected() - results().length];
      if (command) runCommand(command);
      else run(results()[selected()], event.ctrlKey || event.metaKey);
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      close();
    }
  }

  return (
    <div class={["command", { "command--open": open() }]} ref={(el) => (root = el)}>
      <div class="command__box">
        <Search class="icon command__search-icon" aria-hidden="true" />
        <input
          ref={(el) => (input = el)}
          class="command__input"
          type="text"
          role="combobox"
          aria-label={tr("findGame")}
          aria-expanded={ariaBool(open())}
          aria-controls="command-results"
          aria-activedescendant={open() && total() > 0 ? optionId(selected()) : undefined}
          aria-autocomplete="list"
          placeholder={tr("findGameEllipsis")}
          spellcheck="false"
          autocomplete="off"
          value={text()}
          onFocus={show}
          onPointerDown={show}
          onInput={(event) => {
            const value = event.currentTarget.value;
            setText(value);
            setOpen(true);
            clearTimeout(timer);
            timer = setTimeout(() => void load(value), DEBOUNCE_MS);
          }}
          onKeyDown={onKeyDown}
        />
        <kbd class="command__kbd">Ctrl K</kbd>
      </div>
      <Show when={open()}>
        <div class="command__panel">
          <Show when={text().trim() === "" && results().length > 0}>
            <div class="command__heading">{tr("recentlyPlayed")}</div>
          </Show>
          <ul id="command-results" class="command__results" role="listbox" aria-label={tr("games")}>
            <For each={results()}>
              {(game, index) => {
                const action = () => primaryAction(game, store.isRunning(game.id));
                const parts = () => splitMatch(game.name, text());
                return (
                  <li
                    id={optionId(index())}
                    role="option"
                    aria-selected={ariaBool(index() === selected())}
                    class={[
                      "command__result",
                      { "command__result--selected": index() === selected() },
                    ]}
                    onPointerMove={() => setSelected(index())}
                    // Keeps focus in the input; the click decides what happens.
                    onPointerDown={(event) => event.preventDefault()}
                    onClick={(event) => {
                      const onButton =
                        event.target instanceof Element && event.target.closest("button");
                      run(game, onButton !== null && onButton !== false);
                    }}
                  >
                    <GameIcon game={game} />
                    <span class="command__name">
                      {parts().before}
                      <mark>{parts().match}</mark>
                      {parts().after}
                    </span>
                    <span class="command__meta">
                      <SourceIcon source={game.source} />
                      <span class="visually-hidden">{sourceName(game.source)}, </span>
                      {game.kind === "app" ? tr("app") : ""}
                      {game.hidden ? tr("hidden") : ""}
                      {game.installed ? tr("installed") : tr("notInstalled")}
                    </span>
                    <Show when={action() === "play" || action() === "install"}>
                      <button
                        type="button"
                        class={["command__act", { "command__act--play": action() === "play" }]}
                        tabindex={-1}
                        aria-label={
                          action() === "play"
                            ? tr(game.kind === "app" ? "startNamed" : "playNamed", {
                                name: game.name,
                              })
                            : tr("installNamed", { name: game.name })
                        }
                        data-tooltip={
                          action() === "play"
                            ? tr(game.kind === "app" ? "startHint" : "playHint")
                            : tr("installHint")
                        }
                      >
                        <Show
                          when={action() === "play"}
                          fallback={<Download class="icon" aria-hidden="true" />}
                        >
                          <Play class="icon" aria-hidden="true" />
                        </Show>
                        {action() === "play"
                          ? tr(game.kind === "app" ? "start" : "play")
                          : tr("install")}
                      </button>
                    </Show>
                  </li>
                );
              }}
            </For>
          </ul>
          <Show when={commands().length > 0}>
            <div class="command__heading">{tr("commands")}</div>
            <ul class="command__results" role="listbox" aria-label={tr("commands")}>
              <For each={commands()}>
                {(command, index) => {
                  const at = () => results().length + index();
                  return (
                    <li
                      id={optionId(at())}
                      role="option"
                      aria-selected={ariaBool(at() === selected())}
                      class={[
                        "command__result",
                        { "command__result--selected": at() === selected() },
                      ]}
                      onPointerMove={() => setSelected(at())}
                      onPointerDown={(event) => event.preventDefault()}
                      onClick={() => runCommand(command)}
                    >
                      <span class="command__icon">{command.icon?.()}</span>
                      <span class="command__name">
                        {splitMatch(command.label, text()).before}
                        <mark>{splitMatch(command.label, text()).match}</mark>
                        {splitMatch(command.label, text()).after}
                      </span>
                      <Show when={command.hint}>
                        <span class="command__meta">{command.hint}</span>
                      </Show>
                    </li>
                  );
                }}
              </For>
            </ul>
          </Show>
          <Show when={total() === 0 && text().trim() !== ""}>
            <p class="command__empty">{tr("noMatch", { text: text().trim() })}</p>
          </Show>
          <div class="command__hints" aria-hidden="true">
            <span>
              <kbd>↑</kbd> <kbd>↓</kbd> {tr("select")}
            </span>
            <span>
              <kbd>{tr("enterKey")}</kbd> {tr("openPage")}
            </span>
            <span>
              <kbd>{tr("ctrlEnterKey")}</kbd> {tr("playOrInstall")}
            </span>
            <span>
              <kbd>{tr("escKey")}</kbd> {tr("closeHint")}
            </span>
          </div>
        </div>
      </Show>
    </div>
  );
}
