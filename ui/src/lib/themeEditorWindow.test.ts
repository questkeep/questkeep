import { describe, expect, it } from "vitest";
import type { UserTheme } from "../bindings/UserTheme";
import {
  decodeState,
  encodeState,
  isEditorState,
  isOpenRequest,
  isPreviewState,
  type EditorState,
} from "./themeEditorWindow";

const theme: UserTheme = {
  id: "mine",
  name: "Mine",
  base: "questkeep",
  overrides: { light: {}, dark: {}, both: {} } as unknown as UserTheme["overrides"],
  css: "",
};
const state: EditorState = {
  draft: theme,
  baseline: theme,
  savedId: null,
  scheme: "dark",
  target: "auto",
};

describe("the theme editor window's messages", () => {
  it("carries the whole editor state through the shell's text", () => {
    expect(decodeState(encodeState(state))).toEqual(state);
    expect(
      decodeState(encodeState({ ...state, savedId: "mine", params: { accent: "#fff" } })),
    ).toEqual({ ...state, savedId: "mine", params: { accent: "#fff" } });
  });

  it("refuses anything that is not a state", () => {
    expect(decodeState(null)).toBeNull();
    expect(decodeState("not json")).toBeNull();
    expect(decodeState(JSON.stringify({ draft: theme, scheme: "dark" }))).toBeNull();
    expect(isEditorState({ ...state, target: "elsewhere" })).toBe(false);
    expect(isEditorState({ ...state, scheme: "blue" })).toBe(false);
  });

  it("knows a preview from a draft with a mode", () => {
    expect(isPreviewState({ draft: theme, scheme: "light" })).toBe(true);
    expect(isPreviewState({ draft: { id: 1 }, scheme: "light" })).toBe(false);
    expect(isPreviewState(null)).toBe(false);
  });

  it("reads requests to edit or create a theme", () => {
    expect(isOpenRequest({ kind: "edit", id: "mine" })).toBe(true);
    expect(isOpenRequest({ kind: "create", from: "questkeep" })).toBe(true);
    expect(isOpenRequest({ kind: "edit" })).toBe(false);
    expect(isOpenRequest({ kind: "delete", id: "mine" })).toBe(false);
  });
});
