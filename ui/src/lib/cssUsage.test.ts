import { describe, expect, it } from "vitest";
import { elementSelector, ruleOf, splitSelectors, usageIndex } from "./cssUsage";

describe("splitSelectors", () => {
  it("splits at top-level commas only", () => {
    expect(splitSelectors(".a, .b:is(.c, .d), [x='1,2']")).toEqual([
      ".a",
      ".b:is(.c, .d)",
      "[x='1,2']",
    ]);
  });
});

describe("ruleOf", () => {
  it("separates custom property definitions from uses", () => {
    const rule = ruleOf(
      ".card",
      "color: var(--qk-color-text); --qk-card-bg: var(--qk-color-surface); padding: calc(var(--qk-space-2) + 1px)",
    );
    expect(rule.selectors).toEqual([".card"]);
    expect(rule.uses).toEqual(["--qk-color-text", "--qk-space-2"]);
    expect(rule.defines).toEqual([{ name: "--qk-card-bg", reads: ["--qk-color-surface"] }]);
  });
});

describe("usageIndex", () => {
  it("lists the selectors of the rules that read a variable", () => {
    const index = usageIndex([
      ruleOf(".card, .tile", "background: var(--qk-color-surface)"),
      ruleOf(".menu", "background: var(--qk-color-surface)"),
    ]);
    expect(index.get("--qk-color-surface")).toEqual([".card", ".tile", ".menu"]);
  });

  it("follows variables built from others, and ignores theme scopes", () => {
    const index = usageIndex([
      ruleOf(
        ':root[data-theme="x"]',
        "--qk-color-accent-soft: color-mix(in srgb, var(--qk-color-accent) 20%, transparent)",
      ),
      ruleOf(".chip", "background: var(--qk-color-accent-soft)"),
      ruleOf(".link", "color: var(--qk-color-accent)"),
    ]);
    expect(index.get("--qk-color-accent")).toEqual([".link", ".chip"]);
    expect(index.get("--qk-color-accent-soft")).toEqual([".chip"]);
  });

  it("survives variables that read each other", () => {
    const index = usageIndex([
      ruleOf(":root", "--a: var(--b); --b: var(--a)"),
      ruleOf(".x", "color: var(--a)"),
    ]);
    expect(index.get("--b")).toEqual([".x"]);
  });
});

describe("elementSelector", () => {
  it("drops states and pseudo-elements", () => {
    expect(elementSelector(".btn:hover")).toBe(".btn");
    expect(elementSelector(".card::before")).toBe(".card");
    expect(elementSelector(".a:focus-visible .b")).toBe(".a .b");
  });
});
