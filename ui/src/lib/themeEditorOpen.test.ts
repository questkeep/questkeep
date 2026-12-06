import { beforeEach, describe, expect, it, vi } from "vitest";
import * as api from "./api";
import { store } from "./store";
import { themeEditor } from "./themeEditor";
import { decodeState } from "./themeEditorWindow";
import { applyAppearance, DEFAULT_APPEARANCE } from "./themes";

vi.mock("./api");
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn<() => void>(),
  convertFileSrc: (path: string) => path,
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn<() => void>() }));

beforeEach(() => {
  vi.clearAllMocks();
  store.reset();
  localStorage.clear();
  applyAppearance({ ...DEFAULT_APPEARANCE, scheme: "dark" });
  vi.mocked(api.openThemeEditorWindow).mockResolvedValue(undefined);
});

describe("opening the theme editor", () => {
  it("opens its window with the new theme and keeps no editor in the main window", async () => {
    expect(themeEditor.createInWindow("questkeep")).toBe(true);
    await vi.waitFor(() => expect(api.openThemeEditorWindow).toHaveBeenCalledTimes(1));
    const [, state] = vi.mocked(api.openThemeEditorWindow).mock.lastCall ?? [];
    expect(decodeState(state ?? null)?.draft).toMatchObject({
      name: "Questkeep custom",
      base: "questkeep",
    });
    // The main window only previews what the window sends.
    expect(themeEditor.isOpen()).toBe(false);
    expect(themeEditor.undocked()).toBe(true);
  });
});
