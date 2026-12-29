/**
 * The theme editor's state: which user theme is being edited, its draft, the live preview, and
 * saving, deleting and exporting user themes. The panel (components/ThemeEditor.tsx) and the
 * theme cards in Settings → Appearance are views of this.
 *
 * While the editor is open the draft is registered under the theme's id and shown through
 * `previewAppearance`, so the saved settings stay untouched; closing shows them again.
 *
 * The editor can also live in a window of its own (`undock`, see themeEditorWindow.ts): that page
 * holds the session and tells the main window what to show, and the main window only previews.
 */
import type { Appearance } from "../bindings/Appearance";
import { createLiveSignal } from "./liveSignal";
import type { Settings } from "../bindings/Settings";
import type { UserTheme } from "../bindings/UserTheme";
import { translator } from "../i18n";
import { themeEditorText } from "../i18n/themeEditor";
import * as api from "./api";
import { locate, selectorsUsing } from "./cssUsage";
import { errorMessage } from "./errors";
import { pickDirectory } from "./pickers";
import { store } from "./store";
import {
  appliedAppearance,
  DEFAULT_THEME_ID,
  effectiveScheme,
  getTheme,
  previewAppearance,
  themes,
  unregisterTheme,
  type ParamValue,
  type Scheme,
} from "./themes";
import {
  baseTheme,
  getUserTheme,
  loadUserThemes,
  registerUserTheme,
  setSavedUserThemes,
  userThemes,
  withSavedTheme,
} from "./userThemeStore";
import {
  encodeState,
  EVENT_GONE,
  EVENT_LOCATE,
  EVENT_LOCATED,
  EVENT_OPEN,
  EVENT_PREVIEW,
  EVENT_SAVED,
  isEditorWindow,
  isLocateRequest,
  isOpenRequest,
  isPreviewState,
  type EditorState,
  type PreviewState,
} from "./themeEditorWindow";
import {
  emptyOverrides,
  exportedTheme,
  isPerScheme,
  uniqueName,
  userThemeId,
  withOverride,
  withoutOverride,
  type ThemeVariable,
} from "./userThemes";

const tr = translator(themeEditorText);

/** While typing, the page follows after this pause; pickers and steppers apply at once. */
export const PREVIEW_DELAY_MS = 60;

/** Where edits go: by kind (colors and shadows to the edited mode, the rest to both), or fixed. */
export type EditTarget = "auto" | "scheme" | "both";

interface Session {
  /** The id the theme is saved under; null for a theme that was never saved. */
  savedId: string | null;
  /** What Discard goes back to, and what "unsaved changes" compares with. */
  baseline: UserTheme;
  /** Parameter values a new theme starts with (those of the theme it was made from). */
  params: Record<string, ParamValue> | undefined;
}

const NO_THEME: UserTheme = { id: "", name: "", base: "", overrides: emptyOverrides(), css: "" };

const [session, setSession] = createLiveSignal<Session | null>(null);
const [draft, setDraft] = createLiveSignal<UserTheme>(NO_THEME);
const [scheme, setScheme] = createLiveSignal<Scheme>("dark");
const [target, setTarget] = createLiveSignal<EditTarget>("auto");
/** Counts up when this module saved the settings, so a settings page can load them again. */
const [settingsSaved, setSettingsSaved] = createLiveSignal(0);
let timer: ReturnType<typeof setTimeout> | undefined;
/** This page is the editor's own window. */
const inWindow = isEditorWindow();
/** Main window: the editor is open in its own window. */
const [undocked, setUndocked] = createLiveSignal(false);
/** Main window: the id of the draft the editor window showed last. */
let remoteId: string | undefined;

const same = (a: UserTheme, b: UserTheme) => JSON.stringify(a) === JSON.stringify(b);

/** Whether the editor is open. */
const isOpen = () => session() !== null;
/** Whether the draft differs from what is saved (or, for a new theme, from how it started). */
const isDirty = () => {
  const current = session();
  return current !== null && !same(draft(), current.baseline);
};
/** Whether the theme in the editor was never saved. */
const isNew = () => session()?.savedId === null;

/** What the main window needs to show the draft. */
function previewState(): PreviewState | null {
  const current = session();
  if (!current) return null;
  return { draft: draft(), scheme: scheme(), params: current.params };
}

/** Everything the editor holds, for the other window. */
function editorState(): EditorState | null {
  const current = session();
  const shown = previewState();
  if (!current || !shown) return null;
  return { ...shown, savedId: current.savedId, baseline: current.baseline, target: target() };
}

/** The editor window tells the main window what to show. */
function announce(): void {
  const shown = previewState();
  if (shown) void api.emitEditorEvent(EVENT_PREVIEW, shown).catch(() => undefined);
}

/** Registers the draft now (cancelling a pending delayed update). */
function flush(): void {
  clearTimeout(timer);
  timer = undefined;
  if (!isOpen()) return;
  registerUserTheme(draft());
  if (inWindow) announce();
}

/** Shows a theme in a mode, whatever the settings say (`extra`: parameter values it starts with). */
function previewTheme(id: string, mode: Scheme, extra: Record<string, ParamValue> | undefined) {
  previewAppearance((applied: Appearance) => ({
    theme: id,
    scheme: mode,
    params: extra && !applied.params[id] ? { ...applied.params, [id]: extra } : applied.params,
  }));
}

/** Shows the draft's theme in the edited mode (the editor window leaves that to the main window). */
function showPreview(): void {
  const current = session();
  if (!current) return;
  if (inWindow) announce();
  else previewTheme(draft().id, scheme(), current.params);
}

/** Puts back what was registered under an id before the draft: the saved theme, or nothing. */
function restoreRegistration(id: string): void {
  const saved = getUserTheme(id);
  if (saved) registerUserTheme(saved);
  else unregisterTheme(id);
}

function begin(next: Session, theme: UserTheme): void {
  setSession(next);
  setDraft(theme);
  setScheme(effectiveScheme());
  setTarget("auto");
  registerUserTheme(theme);
  showPreview();
}

/** False (with a toast) when the editor holds unsaved changes that opening would lose. */
function free(): boolean {
  if (!isDirty()) {
    if (isOpen()) endSession();
    return true;
  }
  store.pushToast("info", tr("busy"));
  return false;
}

const takenIds = () => themes().map((theme) => theme.id);
const takenNames = () => themes().map((theme) => theme.name);

/**
 * Opens the editor on a new theme made from an existing one: a copy of a user theme, or a theme
 * based on a built-in or plugin theme (its saved parameter values come along).
 */
function create(fromId: string): boolean {
  if (undocked()) return askWindow({ kind: "create", from: fromId });
  if (!free()) return false;
  const source = getUserTheme(fromId);
  const from = getTheme(fromId) ?? getTheme(DEFAULT_THEME_ID);
  const name = uniqueName(
    tr(source ? "copyName" : "customName", { name: source?.name ?? from?.name ?? "Questkeep" }),
    takenNames(),
  );
  const theme: UserTheme = source
    ? { ...source, name, id: userThemeId(name, takenIds()) }
    : {
        id: userThemeId(name, takenIds()),
        name,
        base: from?.id ?? DEFAULT_THEME_ID,
        overrides: emptyOverrides(),
        css: "",
      };
  begin({ savedId: null, baseline: theme, params: appliedAppearance()?.params[fromId] }, theme);
  return true;
}

/** Opens the editor on a saved user theme. */
function edit(id: string): boolean {
  if (undocked()) return askWindow({ kind: "edit", id });
  const theme = getUserTheme(id);
  if (!theme) return false;
  if (session()?.savedId === id) return true;
  if (!free()) return false;
  begin({ savedId: id, baseline: theme, params: undefined }, theme);
  return true;
}

/** Opens the editor window on a new theme made from an existing one. */
function createInWindow(fromId: string): boolean {
  const opened = create(fromId);
  if (opened && !inWindow) void undock();
  return opened;
}

/** Opens the editor window on a saved user theme. */
function editInWindow(id: string): boolean {
  const opened = edit(id);
  if (opened && !inWindow) void undock();
  return opened;
}

/** Changes the draft. The page follows at once (`now`) or after a short pause (typing). */
function update(patch: Partial<UserTheme>, now = false): void {
  if (!isOpen()) return;
  setDraft({ ...draft(), ...patch });
  clearTimeout(timer);
  if (now) flush();
  else timer = setTimeout(flush, PREVIEW_DELAY_MS);
}

/** The scheme (or both) a change to a variable goes to with the current "applies to" choice. */
function targetOf(variable: ThemeVariable): Scheme | "both" {
  const choice = target();
  if (choice === "both" || (choice === "auto" && !isPerScheme(variable))) return "both";
  return scheme();
}

/** Sets a variable's override in the draft; `undefined` removes it (back to the base theme). */
function setOverride(variable: ThemeVariable, value: string | undefined, now = false): void {
  const overrides = draft().overrides;
  update(
    {
      overrides:
        value === undefined
          ? withoutOverride(overrides, variable.name, scheme())
          : withOverride(overrides, variable.name, value, targetOf(variable), scheme()),
    },
    now,
  );
}

/** Switches which mode is edited; the page shows that mode while the editor is open. */
function setEditScheme(next: Scheme): void {
  setScheme(next);
  showPreview();
}

/** Throws the changes away: back to the saved theme (or to how the new theme started). */
function discard(): void {
  const current = session();
  if (!current) return;
  setDraft(current.baseline);
  flush();
}

/** Ends the editing here: the draft goes, the saved appearance shows again. */
function endSession(): void {
  const current = session();
  if (!current) return;
  clearTimeout(timer);
  timer = undefined;
  const id = draft().id;
  setSession(null);
  setDraft(NO_THEME);
  restoreRegistration(id);
  if (!inWindow) previewAppearance(null);
}

/** Closes the editor without saving and shows the saved appearance again. */
function close(): void {
  endSession();
  // The main window hears of the closed window and shows the saved appearance.
  if (inWindow) void api.closeThemeEditorWindow().catch(() => undefined);
}

// ---------------------------------------------------------------------------------------------
// The editor in its own window

/** Main window: the editor moves to a window of its own, the draft and all. */
async function undock(): Promise<boolean> {
  const state = editorState();
  if (!state || inWindow) return false;
  flush();
  try {
    await api.openThemeEditorWindow(tr("windowTitle"), encodeState({ ...state, draft: draft() }));
  } catch (error) {
    store.pushToast("error", errorMessage(error));
    return false;
  }
  // The registered draft and the preview stay: the window keeps them up to date from here on.
  clearTimeout(timer);
  timer = undefined;
  remoteId = state.draft.id;
  setUndocked(true);
  setSession(null);
  setDraft(NO_THEME);
  return true;
}

/** Main window: asks the open editor window to edit or create a theme, and brings it forward. */
function askWindow(request: { kind: "edit"; id: string } | { kind: "create"; from: string }) {
  void api.emitEditorEvent(EVENT_OPEN, request).catch(() => undefined);
  void api.openThemeEditorWindow(tr("windowTitle")).catch(() => undefined);
  return true;
}

/** Editor window: takes over the state it was opened with. */
function restore(state: EditorState): void {
  setSession({ savedId: state.savedId, baseline: state.baseline, params: state.params });
  setDraft(state.draft);
  setScheme(state.scheme);
  setTarget(state.target);
  registerUserTheme(state.draft);
  showPreview();
}

/** Main window: shows what the editor window sends. */
function showRemote(state: PreviewState): void {
  if (remoteId !== undefined && remoteId !== state.draft.id) restoreRegistration(remoteId);
  remoteId = state.draft.id;
  setUndocked(true);
  registerUserTheme(state.draft);
  previewTheme(state.draft.id, state.scheme, state.params);
}

/** Main window: the editor window is gone, so the saved appearance shows again. */
function endRemote(): void {
  if (!undocked()) return;
  setUndocked(false);
  if (remoteId !== undefined) restoreRegistration(remoteId);
  remoteId = undefined;
  previewAppearance(null);
}

/** Main window: reads the themes and settings the editor window saved. */
async function reloadSaved(): Promise<void> {
  try {
    await loadUserThemes(remoteId);
    store.applySettings(await api.getSettings());
    setSettingsSaved((n) => n + 1);
  } catch (error) {
    store.pushToast("error", errorMessage(error));
  }
}

const noStop = () => undefined;

function listenAll(handlers: Record<string, (payload: unknown) => void>): () => void {
  const stops: Promise<() => void>[] = Object.entries(handlers).map(([name, handler]) => {
    try {
      return api.onEditorEvent(name, handler).catch(() => noStop);
    } catch {
      // Without the shell (a plain browser, tests) there are no windows to follow.
      return Promise.resolve(noStop);
    }
  });
  return () => {
    for (const stop of stops) void stop.then((off) => off()).catch(() => undefined);
  };
}

/** Main window: follows the editor window. Returns the function that stops. */
function connect(): () => void {
  const stop = listenAll({
    [EVENT_PREVIEW]: (payload) => {
      if (isPreviewState(payload)) showRemote(payload);
    },
    [EVENT_SAVED]: () => void reloadSaved(),
    [EVENT_LOCATE]: (payload) => {
      if (!isLocateRequest(payload)) return;
      const count = locate(payload.selectors, payload.index);
      void api.emitEditorEvent(EVENT_LOCATED, { count }).catch(() => undefined);
    },
    [EVENT_GONE]: () => {
      endRemote();
      void reloadSaved();
    },
  });
  return stop;
}

/** Editor window: follows requests of the main window. Returns the function that stops. */
function connectWindow(): () => void {
  return listenAll({
    [EVENT_OPEN]: (payload) => {
      if (!isOpenRequest(payload)) return;
      if (payload.kind === "edit") edit(payload.id);
      else create(payload.from);
    },
    [EVENT_LOCATED]: (payload) => {
      const count =
        typeof payload === "object" && payload !== null
          ? (payload as { count?: unknown }).count
          : 1;
      if (count === 0) store.pushToast("info", tr("notShown"));
    },
  });
}

/** Saves the settings with another appearance and tells the app and open settings pages. */
async function saveAppearance(change: (appearance: Appearance) => Appearance): Promise<void> {
  const settings = await api.getSettings();
  const next: Settings = { ...settings, appearance: change(settings.appearance) };
  await api.saveSettings(next);
  store.applySettings(next);
  setSettingsSaved((n) => n + 1);
}

/**
 * Saves the draft. A new theme (also "save as copy") gets its id from its name and becomes the
 * selected theme; the editor then continues on the saved theme. Resolves to whether it worked.
 */
async function save(asCopy = false): Promise<boolean> {
  const current = session();
  if (!current) return false;
  flush();
  const draftId = draft().id;
  let name = draft().name.trim();
  if (name === "") {
    store.pushToast("error", tr("needsName"));
    return false;
  }
  const creating = asCopy || current.savedId === null;
  if (asCopy && name === current.baseline.name) {
    name = uniqueName(tr("copyName", { name }), takenNames());
  }
  const theme: UserTheme = {
    ...draft(),
    name,
    id: creating
      ? userThemeId(
          name,
          takenIds().filter((id) => id !== draftId || asCopy),
        )
      : draftId,
  };
  try {
    await api.saveUserTheme(theme);
  } catch (error) {
    store.pushToast("error", errorMessage(error));
    return false;
  }
  setSavedUserThemes(withSavedTheme(theme));
  if (theme.id !== draftId) restoreRegistration(draftId);
  setSession({ savedId: theme.id, baseline: theme, params: current.params });
  setDraft(theme);
  showPreview();
  if (creating) {
    const params = current.params ?? appliedAppearance()?.params[draftId];
    try {
      await saveAppearance((appearance) => ({
        ...appearance,
        theme: theme.id,
        params:
          params && !appearance.params[theme.id]
            ? { ...appearance.params, [theme.id]: params }
            : appearance.params,
      }));
    } catch (error) {
      store.pushToast("error", errorMessage(error));
    }
  }
  if (inWindow) void api.emitEditorEvent(EVENT_SAVED, null).catch(() => undefined);
  store.pushToast("info", tr("saved", { name }));
  return true;
}

/** Deletes a saved user theme; when it was the selected theme, its base theme takes over. */
async function remove(id: string): Promise<boolean> {
  const theme = getUserTheme(id);
  if (!theme) return false;
  if (session()?.savedId === id) close();
  try {
    await api.deleteUserTheme(id);
    setSavedUserThemes(userThemes().filter((t) => t.id !== id));
    if (appliedAppearance()?.theme === id) {
      const fallback = getTheme(theme.base) ? theme.base : DEFAULT_THEME_ID;
      await saveAppearance((appearance) => {
        const { [id]: _removed, ...params } = appearance.params;
        return { ...appearance, theme: fallback, params };
      });
    }
  } catch (error) {
    store.pushToast("error", errorMessage(error));
    return false;
  }
  if (inWindow) void api.emitEditorEvent(EVENT_SAVED, null).catch(() => undefined);
  store.pushToast("info", tr("deleted", { name: theme.name }));
  return true;
}

/** Asks for a folder and writes a saved user theme there as a plugin. */
async function exportPlugin(id: string): Promise<string | null> {
  const theme = getUserTheme(id);
  if (!theme) return null;
  try {
    const folder = await pickDirectory();
    if (folder === null) return null;
    const path = await api.exportUserTheme(id, folder, exportedTheme(theme, baseTheme(theme)));
    store.pushToast("info", tr("exported", { path }));
    return path;
  } catch (error) {
    store.pushToast("error", errorMessage(error));
    return null;
  }
}

/** The most selectors one request carries (a variable used everywhere has hundreds). */
const MAX_SELECTORS = 80;
/** Which of its places each variable shows next. */
const locateNext = new Map<string, number>();

/** Editor window: the selectors that use a variable in the app. */
function usageOf(name: string): string[] {
  return selectorsUsing(name);
}

/** Editor window: outlines the next place a variable is used in the main window. */
function locateVariable(name: string): void {
  const index = locateNext.get(name) ?? 0;
  locateNext.set(name, index + 1);
  const selectors = usageOf(name).slice(0, MAX_SELECTORS);
  if (selectors.length === 0) {
    store.pushToast("info", tr("notShown"));
    return;
  }
  void api.emitEditorEvent(EVENT_LOCATE, { selectors, index }).catch(() => undefined);
}

export const themeEditor = {
  usageOf,
  locateVariable,
  /** The editor is open here (as a panel of this window, or this is the editor window). */
  isOpen,
  /** Main window: the editor is open in its own window. */
  undocked,
  /** Whether this page is the editor's own window. */
  inWindow,
  /** The theme being edited, wherever the editor is open; undefined when it is closed. */
  editingId: (): string | undefined => (isOpen() ? draft().id : undocked() ? remoteId : undefined),
  undock,
  restore,
  connect,
  connectWindow,
  isDirty,
  isNew,
  /** The theme as edited (meaningful while the editor is open). */
  draft,
  /** The mode whose overrides are edited and previewed. */
  scheme,
  setEditScheme,
  target,
  setTarget,
  targetOf,
  create,
  edit,
  createInWindow,
  editInWindow,
  update,
  setOverride,
  discard,
  save,
  close,
  remove,
  exportPlugin,
  settingsSaved,
  /** The parameter values a theme that was never saved starts with (and is previewed with). */
  startParams: () => session()?.params,
  /** Registers the draft again (its base theme changed: a plugin was loaded again). */
  refresh: () => {
    if (isOpen()) registerUserTheme(draft());
  },
};
