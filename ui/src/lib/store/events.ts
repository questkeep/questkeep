import { batch, type Setter } from "solid-js";
import type { CoreEvent } from "../../bindings/CoreEvent";
import type { Game } from "../../bindings/Game";
import { translator } from "../../i18n";
import { shellCommon } from "../../i18n/shellCommon";
import * as api from "../api";
import { errorMessage } from "../errors";
import { emitCoreEvent } from "../extensions/registry";
import { emitScriptRunEvent } from "../scriptRun";
import type { BackgroundWork } from "../backgroundWork";
import type { createSyncTracker } from "../syncStatus";
import type { Toast } from "./types";

const tr = translator(shellCommon);

export interface EventsDeps {
  syncTracker: ReturnType<typeof createSyncTracker>;
  selectedId: () => string | null;
  selectGame: (id: string | null) => void;
  setGames: Setter<Game[]>;
  upsertGame: (game: Game) => void;
  setRunningState: (id: string, value: boolean) => void;
  bumpCover: (ids: readonly string[]) => void;
  scheduleRefresh: () => void;
  scheduleStartRefresh: () => void;
  setLibraryRevision: Setter<number>;
  setScriptsRevision: Setter<number>;
  setBackgroundWork: Setter<BackgroundWork>;
  setBackupProgress: Setter<{ done: number; total: number } | null>;
  setBackupsChanged: Setter<number>;
  setQuitDuringBackup: Setter<boolean>;
  setActivityChange: Setter<{ seq: number; gameIds: readonly string[] }>;
  setSiteIconsVersion: Setter<number>;
  showToast: (kind: Toast["kind"], message: string, action?: Toast["action"]) => void;
  pushToast: (kind: Toast["kind"], message: string, action?: Toast["action"]) => void;
  loadSyncTimes: () => Promise<void>;
  loadAccountWarnings: () => Promise<void>;
  loadNotifications: () => Promise<void>;
  loadCategories: () => Promise<void>;
  loadPlugins: () => Promise<void>;
  loadPluginUpdates: () => Promise<void>;
  loadProviders: () => Promise<void>;
  loadSiteIcons: () => Promise<void>;
}

/** What the app does when the core reports an event. */
export function createEvents(deps: EventsDeps) {
  const {
    syncTracker,
    selectedId,
    selectGame,
    setGames,
    upsertGame,
    setRunningState,
    bumpCover,
    scheduleRefresh,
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
    loadNotifications,
    loadCategories,
    loadPlugins,
    loadPluginUpdates,
    loadProviders,
    loadSiteIcons,
  } = deps;

  function handleCoreEvent(event: CoreEvent) {
    // The output of a script run from the script dialog is for that dialog only (and can be many
    // events): extensions don't hear it.
    if (event.type !== "scriptOutput") emitCoreEvent(event);
    // Extensions written before removals came in one event still hear one per game.
    if (event.type === "gamesRemoved") {
      for (const id of event.ids) emitCoreEvent({ type: "gameRemoved", id });
    }
    emitScriptRunEvent(event);
    switch (event.type) {
      case "gamesChanged":
      case "gamesRemoved":
      case "libraryScanned":
      case "gameStarted":
      case "gameStopped":
        scheduleStartRefresh();
        setLibraryRevision((n) => n + 1);
        break;
      default:
        break;
    }
    switch (event.type) {
      case "gamesChanged":
        bumpCover(event.ids);
        scheduleRefresh();
        break;
      case "gamesRemoved": {
        const removed = new Set(event.ids);
        batch(() => {
          setGames((list) => list.filter((g) => !removed.has(g.id)));
          for (const id of event.ids) setRunningState(id, false);
          const selected = selectedId();
          if (selected !== null && removed.has(selected)) selectGame(null);
        });
        scheduleRefresh();
        break;
      }
      case "scansQueued":
      case "scanStarted":
      case "scanFailed":
        syncTracker.handle(event);
        break;
      case "libraryScanned":
        syncTracker.handle(event);
        scheduleRefresh();
        void loadSyncTimes();
        void loadAccountWarnings();
        break;
      case "gameStarted":
        setRunningState(event.id, true);
        break;
      case "gameStopped":
        setRunningState(event.id, false);
        api
          .getGame(event.id)
          .then(upsertGame)
          .catch((error: unknown) => pushToast("error", errorMessage(error)));
        break;
      case "gameError":
        showToast("error", event.message);
        break;
      case "notified":
      case "notificationsChanged":
        void loadNotifications();
        break;
      case "scriptsChanged":
        setScriptsRevision((n) => n + 1);
        break;
      case "installFinished":
        api
          .getGame(event.id)
          .then((game) => {
            upsertGame(game);
            pushToast("info", tr("installed", { name: game.name }), {
              label: tr(game.kind === "app" ? "start" : "play"),
              run: () =>
                void api.launchGame(game.id).catch((error: unknown) => {
                  pushToast("error", errorMessage(error));
                }),
            });
          })
          .catch((error: unknown) => pushToast("error", errorMessage(error)));
        break;
      case "categoriesChanged":
        void loadCategories();
        break;
      case "pluginsChanged":
        // Plugin stores come and go: the store list and what games can do follow.
        void loadPlugins().catch(() => undefined);
        void loadPluginUpdates().catch(() => undefined);
        void loadProviders().catch(() => undefined);
        scheduleRefresh();
        break;
      case "pluginUpdatesChanged":
        // The update check (at start, every 12 hours, or "Check now") found something different.
        void loadPluginUpdates().catch(() => undefined);
        break;
      case "backgroundWork":
        setBackgroundWork((work) => ({ ...work, [event.queue]: event.pending }));
        break;
      case "backupProgress":
        setBackupProgress({ done: event.done, total: event.total });
        break;
      case "backupFinished":
        batch(() => {
          setBackupProgress(null);
          setBackupsChanged((n) => n + 1);
        });
        if (event.error !== null) pushToast("error", tr("backupFailed", { error: event.error }));
        break;
      case "quitDuringBackup":
        setQuitDuringBackup(true);
        break;
      case "activityAdded":
        setActivityChange((last) => ({ seq: last.seq + 1, gameIds: event.gameIds }));
        break;
      case "siteIconsChanged":
        setSiteIconsVersion((v) => v + 1);
        void loadSiteIcons();
        break;
    }
  }

  return { handleCoreEvent };
}
