import { translator } from "../i18n";
import { librarySidebar } from "../i18n/librarySidebar";
import { pages } from "./extensions/registry";
import { composeSidebar, type KnownPage } from "./sidebarPages";
import { store } from "./store";
import type { ViewSection } from "../bindings/ViewSection";

const tr = translator(librarySidebar);

/** The pages the sidebar can show right now, in their default order. */
export function knownPages(): KnownPage[] {
  return [
    ...(store.showStartPage() ? [{ key: "home", name: tr("home") }] : []),
    ...(store.showStatisticsPage() ? [{ key: "statistics", name: tr("statistics") }] : []),
    ...pages().map((entry) => ({ key: entry.key, name: entry.page.title })),
  ];
}

/** The sidebar as shown: the main section, then the view sections, with the pages placed. */
export const sidebarSections = (): ViewSection[] =>
  composeSidebar(store.sections(), knownPages(), store.sidebarPages());
