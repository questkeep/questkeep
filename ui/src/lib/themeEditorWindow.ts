/**
 * The theme editor in a window of its own. The main window shows the theme being edited; the
 * editor window holds the draft. They talk through events, and the shell (`theme_editor_window.rs`)
 * creates the window and hands it the editor's state when it opens.
 *
 *   editor -> main   `preview`  the draft and edited mode, on every change: the main window shows them
 *   editor -> main   `saved`    a theme was saved or deleted: the main window reloads themes and settings
 *   editor -> main   `locate`   selectors and a running number: outline that element in the app
 *   main   -> editor `located`  how many matching elements are on screen (0: none to outline)
 *   shell  -> main   `gone`     the window closed
 *   main   -> editor `open`     edit or create another theme in the open window
 */
import type { UserTheme } from "../bindings/UserTheme";
import type { ParamValue, Scheme } from "./themes";

/** Which window this page is: the editor window is started with `?window=theme-editor`. */
export const isEditorWindow = () =>
  typeof location !== "undefined" &&
  new URLSearchParams(location.search).get("window") === "theme-editor";

export const EVENT_PREVIEW = "qk:theme-editor-preview";
export const EVENT_SAVED = "qk:theme-editor-saved";
export const EVENT_OPEN = "qk:theme-editor-open";
export const EVENT_LOCATE = "qk:theme-editor-locate";
export const EVENT_LOCATED = "qk:theme-editor-located";
export const EVENT_GONE = "qk:theme-editor-gone";

/** Where edits go; see `EditTarget` in themeEditor.ts. */
export type EditorTarget = "auto" | "scheme" | "both";

/** What the main window needs to show a draft. */
export interface PreviewState {
  draft: UserTheme;
  scheme: Scheme;
  /** Parameter values a theme that was never saved starts with. */
  params?: Record<string, ParamValue>;
}

/** Everything the editor holds: handed over when it moves between windows. */
export interface EditorState extends PreviewState {
  /** The id the theme is saved under; null for a theme that was never saved. */
  savedId: string | null;
  /** What Discard goes back to. */
  baseline: UserTheme;
  target: EditorTarget;
}

/** A request from the main window to the open editor window. */
export type OpenRequest = { kind: "edit"; id: string } | { kind: "create"; from: string };

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const isTheme = (value: unknown): value is UserTheme =>
  isRecord(value) &&
  typeof value.id === "string" &&
  typeof value.name === "string" &&
  typeof value.base === "string" &&
  typeof value.css === "string" &&
  isRecord(value.overrides);

const isScheme = (value: unknown): value is Scheme => value === "light" || value === "dark";

export function isPreviewState(value: unknown): value is PreviewState {
  return (
    isRecord(value) &&
    isTheme(value.draft) &&
    isScheme(value.scheme) &&
    (value.params === undefined || isRecord(value.params))
  );
}

export function isEditorState(value: unknown): value is EditorState {
  return (
    isPreviewState(value) &&
    "baseline" in value &&
    isTheme(value.baseline) &&
    "savedId" in value &&
    (value.savedId === null || typeof value.savedId === "string") &&
    "target" in value &&
    (value.target === "auto" || value.target === "scheme" || value.target === "both")
  );
}

export function isOpenRequest(value: unknown): value is OpenRequest {
  if (!isRecord(value)) return false;
  return (
    (value.kind === "edit" && typeof value.id === "string") ||
    (value.kind === "create" && typeof value.from === "string")
  );
}

/** The state as the shell carries it. */
export const encodeState = (state: EditorState) => JSON.stringify(state);

/** The state from the shell's text; null when it is not one. */
export function decodeState(text: string | null): EditorState | null {
  if (text === null) return null;
  try {
    const value: unknown = JSON.parse(text);
    return isEditorState(value) ? value : null;
  } catch {
    return null;
  }
}

/** A request to outline where a variable is used. */
export interface LocateRequest {
  selectors: string[];
  /** Which of the matching elements: 0, 1, 2 … (wraps). */
  index: number;
}

export function isLocateRequest(value: unknown): value is LocateRequest {
  return (
    isRecord(value) &&
    Array.isArray(value.selectors) &&
    value.selectors.every((selector) => typeof selector === "string") &&
    typeof value.index === "number"
  );
}
