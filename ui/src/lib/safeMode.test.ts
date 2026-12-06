import { afterEach, describe, expect, it } from "vitest";
import { pluginStatus } from "./plugins";
import { applyAppearance, applyCachedAppearance, DEFAULT_APPEARANCE } from "./themes";
import { isSafeMode } from "./safeMode";
import { makePlugin } from "../test-utils";

afterEach(() => {
  delete window.questkeepSafeMode;
  localStorage.clear();
});

describe("safe mode", () => {
  it("is off unless the shell set the flag", () => {
    expect(isSafeMode()).toBe(false);
    window.questkeepSafeMode = true;
    expect(isSafeMode()).toBe(true);
  });

  it("shows the default theme whatever is chosen, and remembers nothing", () => {
    window.questkeepSafeMode = true;
    applyAppearance({ ...DEFAULT_APPEARANCE, theme: "some-broken-theme", scheme: "light" });
    expect(document.documentElement.dataset.theme).toBe(DEFAULT_APPEARANCE.theme);
    expect(document.documentElement.dataset.scheme).toBe("light");
    expect(localStorage.getItem("questkeep.appearance")).toBeNull();
  });

  it("ignores the cached theme", () => {
    localStorage.setItem(
      "questkeep.appearance",
      JSON.stringify({ scheme: "dark", theme: "cached", css: "", vars: {}, attrs: {} }),
    );
    window.questkeepSafeMode = true;
    applyCachedAppearance();
    expect(document.documentElement.dataset.theme).not.toBe("cached");
  });

  it("lists an enabled plugin as suspended", () => {
    expect(pluginStatus({ ...makePlugin(), suspended: true })).toBe("suspended");
    expect(pluginStatus({ ...makePlugin(), enabled: false, suspended: true })).toBe("disabled");
  });
});
