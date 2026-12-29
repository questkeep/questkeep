import ExternalLink from "@lucide/solid/icons/external-link";
import Wrench from "@lucide/solid/icons/wrench";
import type { GameCopy } from "../bindings/GameCopy";
import { translator } from "../i18n";
import { shellMenus } from "../i18n/shellMenus";
import type { MenuEntry } from "./Menu";

const tr = translator(shellMenus);
const externalIcon = () => <ExternalLink class="icon" aria-hidden="true" />;

/*
 * Pieces every game menu shares (the list's context menu, the selection's menu, the game page's
 * "More" menu), so the three keep one order: play, everyday changes, open/go to, extensions and
 * Manage, then the removing entries.
 */

/** The "Manage" submenu: rarely used actions (metadata, sessions, combining, app or game). */
export function manageEntry(entries: () => MenuEntry[]): MenuEntry {
  return {
    kind: "submenu",
    label: tr("manage"),
    icon: () => <Wrench class="icon" aria-hidden="true" />,
    entries,
  };
}

/** "Show in <store>" for one copy with a launcher page, a "Show in store" submenu for several. */
export function showInEntries(
  copies: GameCopy[],
  label: (copy: GameCopy) => string,
  open: (copy: GameCopy) => void,
): MenuEntry[] {
  if (copies.length <= 1) {
    return copies.map((copy) => ({
      label: tr("showIn", { store: label(copy) }),
      icon: externalIcon,
      onSelect: () => open(copy),
    }));
  }
  return [
    {
      kind: "submenu",
      label: tr("showInStore"),
      icon: externalIcon,
      entries: () => copies.map((copy) => ({ label: label(copy), onSelect: () => open(copy) })),
    },
  ];
}
