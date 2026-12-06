import type { LibraryView } from "../bindings/LibraryView";
import type { SidebarPage } from "../bindings/SidebarPage";
import type { ViewSection } from "../bindings/ViewSection";
import { defaultQuery } from "./query";

/** The section without a title above the others: it holds pages only. */
export const MAIN_SECTION = "main";

const PAGE_PREFIX = "page:";

/** A page of the sidebar (Home, Statistics, a plugin's page) as the sidebar knows it. */
export interface KnownPage {
  /** `home`, `statistics` or the key of a plugin's page. */
  key: string;
  name: string;
}

export const isPageId = (id: string) => id.startsWith(PAGE_PREFIX);
export const pageKeyOf = (id: string) => id.slice(PAGE_PREFIX.length);

/**
 * A page shaped like a view, so the editor can move pages with the same functions as views
 * (they differ only in what the sidebar draws and that they cannot be renamed or deleted).
 */
function pageAsView(page: KnownPage, name: string | null): LibraryView {
  return {
    id: PAGE_PREFIX + page.key,
    name: name || page.name,
    icon: "",
    query: defaultQuery(),
    layout: "grid",
    group: "none",
    groupList: false,
    columns: [],
  };
}

/**
 * The sidebar as shown: the main section first (the pages without a place of their own come after
 * the placed ones, in their default order), then every view section with its pages. `known`
 * lists the pages that exist now in their default order; placements of other pages are ignored.
 */
export function composeSidebar(
  sections: readonly ViewSection[],
  known: readonly KnownPage[],
  placements: readonly SidebarPage[],
): ViewSection[] {
  const byKey = new Map(known.map((page) => [page.key, page]));
  const sectionIds = new Set(sections.map((section) => section.id));
  // One placement per page (the last one wins), in the order of the list.
  const placed = new Map<string, SidebarPage>();
  for (const placement of placements) {
    if (!byKey.has(placement.key)) continue;
    placed.delete(placement.key);
    placed.set(placement.key, placement);
  }
  const all: SidebarPage[] = [];
  for (const placement of placed.values()) {
    const there = placement.section === MAIN_SECTION || sectionIds.has(placement.section);
    all.push(
      there
        ? placement
        : { key: placement.key, section: MAIN_SECTION, after: null, name: placement.name },
    );
  }
  for (const page of known) {
    if (!placed.has(page.key)) {
      all.push({ key: page.key, section: MAIN_SECTION, after: null, name: null });
    }
  }
  const pageViews = (list: readonly SidebarPage[]) =>
    list.flatMap((p) => {
      const page = byKey.get(p.key);
      return page ? [pageAsView(page, p.name)] : [];
    });
  const inSection = (id: string) => all.filter((placement) => placement.section === id);

  const main: ViewSection = {
    id: MAIN_SECTION,
    name: "",
    views: pageViews(inSection(MAIN_SECTION)),
  };
  const rest = sections.map((section) => {
    const own = inSection(section.id);
    const ids = new Set(section.views.map((view) => view.id));
    const views = pageViews(own.filter((p) => p.after === null));
    for (const view of section.views) {
      views.push(view, ...pageViews(own.filter((p) => p.after === view.id)));
    }
    // Pages that follow a view this section no longer has go to its end.
    views.push(...pageViews(own.filter((p) => p.after !== null && !ids.has(p.after))));
    return { ...section, views };
  });
  return [main, ...rest];
}

/** The sections of real views and the places of the pages, from the sidebar as arranged. */
export function splitSidebar(
  composed: readonly ViewSection[],
  previous: readonly SidebarPage[],
  known: readonly KnownPage[],
): { sections: ViewSection[]; placements: SidebarPage[] } {
  const placements: SidebarPage[] = [];
  const sections: ViewSection[] = [];
  const names = new Map(previous.map((p) => [p.key, p.name]));
  for (const section of composed) {
    let after: string | null = null;
    const views: LibraryView[] = [];
    for (const view of section.views) {
      if (isPageId(view.id)) {
        const key = pageKeyOf(view.id);
        placements.push({ key, section: section.id, after, name: names.get(key) ?? null });
      } else {
        views.push(view);
        after = view.id;
      }
    }
    if (section.id !== MAIN_SECTION) sections.push({ ...section, views });
  }
  // Pages that do not exist now (a disabled plugin) keep their place for when they come back.
  const now = new Set(known.map((page) => page.key));
  return { sections, placements: [...placements, ...previous.filter((p) => !now.has(p.key))] };
}

/**
 * Whether an arrangement is allowed: the main section stays first and holds pages only. The
 * editor keeps the old arrangement otherwise.
 */
export function validArrangement(composed: readonly ViewSection[]): boolean {
  const [first, ...rest] = composed;
  return (
    first?.id === MAIN_SECTION &&
    first.views.every((view) => isPageId(view.id)) &&
    rest.every((section) => section.id !== MAIN_SECTION)
  );
}
