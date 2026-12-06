import { describe, expect, it } from "vitest";
import type { LibraryView } from "../bindings/LibraryView";
import type { SidebarPage } from "../bindings/SidebarPage";
import type { ViewSection } from "../bindings/ViewSection";
import { defaultQuery } from "./query";
import { composeSidebar, splitSidebar, validArrangement, type KnownPage } from "./sidebarPages";
import { applyDrop } from "./views";

const view = (id: string): LibraryView => ({
  id,
  name: id,
  icon: "bookmark",
  query: defaultQuery(),
  layout: "grid",
  group: "none",
  groupList: false,
  columns: [],
});

const sections: ViewSection[] = [
  { id: "lib", name: "Library", views: [view("all"), view("fav")] },
  { id: "other", name: "Other", views: [view("hidden")] },
];
const known: KnownPage[] = [
  { key: "home", name: "Home" },
  { key: "statistics", name: "Statistics" },
  { key: "todo:list", name: "TODO List" },
];
const shape = (list: ViewSection[]) =>
  list.map((s) => `${s.id}:${s.views.map((v) => v.id).join(",")}`);

describe("composeSidebar", () => {
  it("puts every page in the main section in the default order when nothing is placed", () => {
    expect(shape(composeSidebar(sections, known, []))).toEqual([
      "main:page:home,page:statistics,page:todo:list",
      "lib:all,fav",
      "other:hidden",
    ]);
  });

  it("follows the placements, after the view they name", () => {
    const placements: SidebarPage[] = [
      { key: "todo:list", section: "lib", after: "all", name: null },
      { key: "statistics", section: "other", after: null, name: null },
    ];
    expect(shape(composeSidebar(sections, known, placements))).toEqual([
      "main:page:home",
      "lib:all,page:todo:list,fav",
      "other:page:statistics,hidden",
    ]);
  });

  it("falls back when a section or view is gone, and ignores pages that do not exist", () => {
    const placements: SidebarPage[] = [
      { key: "home", section: "deleted", after: null, name: null },
      { key: "statistics", section: "other", after: "removed", name: null },
      { key: "gone", section: "lib", after: null, name: null },
    ];
    expect(shape(composeSidebar(sections, known, placements))).toEqual([
      "main:page:home,page:todo:list",
      "lib:all,fav",
      "other:hidden,page:statistics",
    ]);
  });
});

describe("page names", () => {
  it("shows the user's name for a page and keeps it through a rearrangement", () => {
    const placements: SidebarPage[] = [
      { key: "todo:list", section: "lib", after: "all", name: "Backlog" },
    ];
    const composed = composeSidebar(sections, known, placements);
    expect(composed[1]?.views.map((v) => v.name)).toEqual(["all", "Backlog", "fav"]);
    expect(composed[0]?.views.map((v) => v.name)).toEqual(["Home", "Statistics"]);
    const split = splitSidebar(composed, placements, known);
    expect(split.placements).toContainEqual({
      key: "todo:list",
      section: "lib",
      after: "all",
      name: "Backlog",
    });
    expect(split.placements).toContainEqual({
      key: "home",
      section: "main",
      after: null,
      name: null,
    });
  });
});

describe("splitSidebar", () => {
  it("returns the views and where each page is, and keeps the places of missing pages", () => {
    const composed = composeSidebar(sections, known, [
      { key: "todo:list", section: "lib", after: "all", name: null },
    ]);
    const previous: SidebarPage[] = [{ key: "off", section: "lib", after: "fav", name: null }];
    const split = splitSidebar(composed, previous, known);
    expect(shape(split.sections)).toEqual(["lib:all,fav", "other:hidden"]);
    expect(split.placements).toEqual([
      { key: "home", section: "main", after: null, name: null },
      { key: "statistics", section: "main", after: null, name: null },
      { key: "todo:list", section: "lib", after: "all", name: null },
      { key: "off", section: "lib", after: "fav", name: null },
    ]);
  });

  it("round-trips a drag of a page into another section", () => {
    const composed = composeSidebar(sections, known, []);
    const next = applyDrop(
      composed,
      { kind: "view", id: "page:statistics" },
      { kind: "view", sectionId: "other", index: 1 },
    );
    const split = splitSidebar(next, [], known);
    expect(split.placements).toContainEqual({
      key: "statistics",
      section: "other",
      after: "hidden",
      name: null,
    });
    expect(shape(composeSidebar(split.sections, known, split.placements))[2]).toBe(
      "other:hidden,page:statistics",
    );
  });
});

describe("validArrangement", () => {
  it("needs the main section first and without views", () => {
    const composed = composeSidebar(sections, known, []);
    expect(validArrangement(composed)).toBe(true);
    const [main, ...rest] = composed;
    expect(main).toBeDefined();
    const first = main as ViewSection;
    expect(validArrangement([...rest, first])).toBe(false);
    expect(validArrangement([{ ...first, views: [view("all")] }, ...rest])).toBe(false);
  });
});
