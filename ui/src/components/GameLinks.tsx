import { translator } from "../i18n";
import { gameSections } from "../i18n/gameSections";
import BookOpen from "@lucide/solid/icons/book-open";
import Globe from "@lucide/solid/icons/globe";
import LifeBuoy from "@lucide/solid/icons/life-buoy";
import MessagesSquare from "@lucide/solid/icons/messages-square";
import Newspaper from "@lucide/solid/icons/newspaper";
import ShoppingBag from "@lucide/solid/icons/shopping-bag";
import Trophy from "@lucide/solid/icons/trophy";
import Wrench from "@lucide/solid/icons/wrench";
import { createEffect, createSignal, For, onSettled, Show } from "solid-js";
import { Dynamic, type JSX } from "@solidjs/web";

import type { GameLink } from "../bindings/GameLink";
import { linkKind, linksThatFit, type CopyLinks, type LinkKind } from "../lib/gamePage";
import { createLinkIcons } from "../lib/linkIcons";
import { openLink } from "./settings/openLink";
import { Menu, type MenuEntry } from "./Menu";
import type { PopoverAnchor } from "./Popover";
import { ariaBool } from "../lib/ariaBool";

const ICONS: Record<LinkKind, (props: { class?: string }) => JSX.Element> = {
  store: ShoppingBag,
  wiki: BookOpen,
  news: Newspaper,
  community: MessagesSquare,
  achievements: Trophy,
  workshop: Wrench,
  support: LifeBuoy,
  web: Globe,
};

/** The site's favicon when it is known and loads, else an icon for the kind of link. */
function LinkIcon(props: { link: GameLink; favicon?: string }) {
  const [broken, setBroken] = createSignal(false);
  createEffect(
    () => props.favicon,
    () => {
      setBroken(false);
    },
    { defer: true },
  );
  return (
    <Show
      when={props.favicon && !broken()}
      fallback={
        <Dynamic
          component={ICONS[linkKind(props.link.name, props.link.url)]}
          class="icon"
          aria-hidden="true"
        />
      }
    >
      <img
        class="icon site-icon"
        src={props.favicon}
        alt=""
        aria-hidden="true"
        draggable="false"
        onError={() => setBroken(true)}
      />
    </Show>
  );
}

const tr = translator(gameSections);

/** Links that must fit with their names before the row shows names. */
const MIN_NAMED = 3;

/**
 * The game's links on one row, with their names when at least a few fit, else as icons (the
 * name is the tooltip and label). Links that don't fit collapse into "+N more" (a menu). A
 * combined game's links that only another store copy brings are in that menu too (button "More
 * links"), under the copy's name.
 */
export function GameLinks(props: { links: GameLink[]; others?: CopyLinks[] }) {
  const others = () => props.others ?? [];
  const allUrls = () => [...props.links, ...others().flatMap((o) => o.links)].map((l) => l.url);
  const [visible, setVisible] = createSignal(Number.POSITIVE_INFINITY);
  const [labels, setLabels] = createSignal(false);
  const [menu, setMenu] = createSignal<PopoverAnchor | null>(null);
  const favicons = createLinkIcons(allUrls);
  let row: HTMLDivElement | undefined;
  let measure: HTMLDivElement | undefined;
  let more: HTMLButtonElement | undefined;

  // A hidden copy of the row with every link gives their widths at the current layout.
  function fit() {
    const copy = measure;
    if (!row || !copy) return;
    const widths = (selector: string) =>
      [...copy.querySelectorAll<HTMLElement>(selector)].map((i) => i.offsetWidth);
    const moreItem = copy.querySelector<HTMLElement>("[data-more]");
    const gap = Number.parseFloat(getComputedStyle(row).columnGap) || 0;
    const moreWidth = moreItem?.offsetWidth ?? 0;
    // With other copies' links the button is always there, so its room is always kept.
    const room = others().length > 0 ? row.clientWidth - moreWidth - gap : row.clientWidth;
    const reserve = others().length > 0 ? 0 : moreWidth;
    const named = linksThatFit(widths("[data-named]"), room, reserve, gap);
    // Names unless too few would fit; icons alone tell links of one kind apart poorly.
    const withNames = named >= Math.min(MIN_NAMED, props.links.length);
    setLabels(withNames);
    setVisible(withNames ? named : linksThatFit(widths("[data-icon]"), room, reserve, gap));
  }

  onSettled(() => {
    fit();
    // The row's width, and the copy's: other links, names or language change what fits while
    // the row keeps its width.
    const observer = new ResizeObserver(() => fit());
    if (row) observer.observe(row);
    if (measure) observer.observe(measure);
    return () => observer.disconnect();
  });
  createEffect(() => [props.links, props.others], fit, { defer: true });

  const menuEntry = (link: GameLink): MenuEntry => ({
    label: link.name,
    icon: () => <LinkIcon link={link} favicon={favicons().get(link.url)} />,
    onSelect: () => void openLink(link.url),
  });
  const menuEntries = (): MenuEntry[] => {
    const entries = hidden().map(menuEntry);
    for (const group of others()) {
      if (entries.length > 0) entries.push({ kind: "separator" });
      entries.push({ kind: "heading", label: group.label }, ...group.links.map(menuEntry));
    }
    return entries;
  };
  const moreLabel = () =>
    others().length > 0 ? tr("moreLinksLabel") : tr("moreLinks", { count: hidden().length });

  const shown = () => props.links.slice(0, visible());
  const hidden = () => props.links.slice(visible());

  return (
    <Show when={props.links.length > 0 || others().length > 0}>
      <div class="game-links-wrap">
        <div
          ref={(el) => (row = el)}
          class={["game-links", { "game-links--labels": labels() }]}
          role="list"
          aria-label={tr("links")}
        >
          <For each={shown()}>
            {(link) => (
              <a
                role="listitem"
                class="game-link"
                href={link.url}
                data-tooltip={labels() ? link.url : `${link.name} · ${link.url}`}
                aria-label={link.name}
                onClick={(event) => {
                  event.preventDefault();
                  void openLink(link.url);
                }}
              >
                <LinkIcon link={link} favicon={favicons().get(link.url)} />
                <span class="game-link__name">{link.name}</span>
              </a>
            )}
          </For>
          <Show when={hidden().length > 0 || others().length > 0}>
            <button
              ref={(el) => (more = el)}
              type="button"
              class="game-link game-link--more"
              aria-haspopup="menu"
              aria-expanded={ariaBool(menu() !== null)}
              onClick={() => {
                const rect = more?.getBoundingClientRect();
                setMenu(menu() || !rect ? null : { rect, align: "end" });
              }}
            >
              {moreLabel()}
            </button>
          </Show>
        </div>
        <div ref={(el) => (measure = el)} class="game-links game-links--measure" aria-hidden="true">
          <For each={props.links}>
            {(link) => (
              <span class="game-link" data-named>
                <LinkIcon link={link} favicon={favicons().get(link.url)} />
                <span class="game-link__name">{link.name}</span>
              </span>
            )}
          </For>
          <For each={props.links}>
            {(link) => (
              <span class="game-link" data-icon>
                <LinkIcon link={link} favicon={favicons().get(link.url)} />
              </span>
            )}
          </For>
          <span class="game-link game-link--more" data-more>
            {others().length > 0
              ? tr("moreLinksLabel")
              : tr("moreLinks", { count: props.links.length })}
          </span>
        </div>
      </div>
      <Show when={menu()}>
        {(at) => (
          <Menu
            anchor={at()}
            label={tr("moreLinksLabel")}
            inside={() => [more]}
            onClose={(returnFocus) => {
              setMenu(null);
              if (returnFocus) more?.focus();
            }}
            entries={menuEntries()}
          />
        )}
      </Show>
    </Show>
  );
}
