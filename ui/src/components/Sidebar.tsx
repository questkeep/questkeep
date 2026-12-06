import Compass from "lucide-solid/icons/compass";
import Copy from "lucide-solid/icons/copy";
import Pencil from "lucide-solid/icons/pencil";
import PencilLine from "lucide-solid/icons/pencil-line";
import Shapes from "lucide-solid/icons/shapes";
import Trash from "lucide-solid/icons/trash";
import { createSignal, For, Show } from "solid-js";
import type { LibraryView } from "../bindings/LibraryView";
import { translator } from "../i18n";
import { librarySidebar } from "../i18n/librarySidebar";
import { isPluginPage } from "../lib/extensions/registry";
import { sidebarSections } from "../lib/sidebarKnown";
import { isPageId, MAIN_SECTION, pageKeyOf } from "../lib/sidebarPages";
import { store } from "../lib/store";
import { IconPicker } from "./IconPicker";
import { Menu, type MenuEntry } from "./Menu";
import type { PopoverAnchor } from "./Popover";
import { SidebarEditor } from "./SidebarEditor";
import { SidebarPageIcon } from "./SidebarPageIcon";
import { ViewIcon } from "./ViewIcon";
import { shownName } from "../lib/views";

const tr = translator(librarySidebar);

const menuLabel = (view: LibraryView | null | undefined) =>
  view ? tr("menuOptions", { name: shownName(view) }) : tr("views");

interface ContextMenu {
  anchor: PopoverAnchor;
  view: LibraryView | null;
  /** The element to focus again when the menu closes. */
  origin: HTMLElement | null;
}

/** Where a context menu opens: at the pointer, or under the element for the keyboard. */
function contextAnchor(event: MouseEvent, element: HTMLElement): PopoverAnchor {
  // The context-menu key fires the event at (0, 0) or without pointer coordinates.
  if (event.clientX === 0 && event.clientY === 0) {
    return { rect: element.getBoundingClientRect(), align: "start" };
  }
  return { x: event.clientX, y: event.clientY };
}

/** Opens the page a sidebar entry stands for. */
function go(key: string) {
  if (key === "home") store.showHome();
  else if (key === "statistics") store.showStatistics();
  else if (isPluginPage(key)) store.showPluginPage(key);
}

function PageItem(props: { pageKey: string; name: string }) {
  const active = () => store.page() === props.pageKey;
  return (
    <li>
      <button
        type="button"
        class="nav-item nav-item--icon view-item"
        classList={{ "nav-item--active": active() }}
        aria-current={active() ? "page" : undefined}
        onClick={() => go(props.pageKey)}
      >
        <SidebarPageIcon pageKey={props.pageKey} />
        <span class="nav-item__text">{props.name}</span>
      </button>
    </li>
  );
}

/**
 * The sidebar: saved views in sections. Picking one applies its filters, sort and layout.
 * Right-click (or the context-menu key) edits a view; "Edit views" switches to edit mode.
 */
export function Sidebar() {
  const [menu, setMenu] = createSignal<ContextMenu | null>(null);
  const [iconFor, setIconFor] = createSignal<{ view: LibraryView; anchor: PopoverAnchor } | null>(
    null,
  );
  // The view whose name to select when edit mode opens from "Rename".
  const [renaming, setRenaming] = createSignal<string | null>(null);

  function startEditing(renameId: string | null) {
    setRenaming(renameId);
    store.setEditingViews(true);
  }

  function entries(target: ContextMenu): MenuEntry[] {
    const view = target.view;
    const edit: MenuEntry = {
      label: tr("editViews"),
      icon: () => <Pencil class="icon" aria-hidden="true" />,
      onSelect: () => startEditing(null),
    };
    if (!view) return [edit];
    return [
      {
        label: tr("rename"),
        icon: () => <PencilLine class="icon" aria-hidden="true" />,
        onSelect: () => startEditing(view.id),
      },
      {
        label: tr("changeIcon"),
        icon: () => <Shapes class="icon" aria-hidden="true" />,
        onSelect: () => {
          const rect = target.origin?.getBoundingClientRect();
          if (rect) setIconFor({ view, anchor: { rect, align: "start" } });
        },
      },
      {
        label: tr("duplicate"),
        icon: () => <Copy class="icon" aria-hidden="true" />,
        onSelect: () => void store.duplicateView(view.id),
      },
      {
        label: tr("deleteView"),
        icon: () => <Trash class="icon" aria-hidden="true" />,
        danger: true,
        onSelect: () => void store.deleteView(view.id),
      },
      { kind: "separator" },
      edit,
    ];
  }

  function ViewItem(props: { view: LibraryView }) {
    const view = () => props.view;
    const active = () => store.page() === "library" && store.activeViewId() === view().id;
    return (
      <li>
        <button
          type="button"
          class="nav-item nav-item--icon view-item"
          classList={{ "nav-item--active": active() }}
          aria-current={active() ? "page" : undefined}
          onClick={() => store.selectView(view().id)}
          onContextMenu={(event) => {
            event.preventDefault();
            event.stopPropagation();
            const element = event.currentTarget;
            setMenu({ anchor: contextAnchor(event, element), view: view(), origin: element });
          }}
        >
          <ViewIcon name={view().icon} />
          <span class="nav-item__text">{shownName(view())}</span>
          <Show when={store.hasDraft(view().id)}>
            <span class="view-item__unsaved" data-tooltip={tr("unsavedChanges")}>
              <span class="visually-hidden">{tr("unsavedHidden")}</span>
            </span>
          </Show>
          <span class="view-item__count">{store.viewCounts()[view().id] ?? ""}</span>
        </button>
      </li>
    );
  }

  return (
    <nav
      class="sidebar"
      classList={{ "sidebar--editing": store.editingViews() }}
      aria-label={tr("libraryViews")}
      onContextMenu={(event) => {
        if (store.editingViews()) return;
        event.preventDefault();
        const element = event.currentTarget;
        setMenu({ anchor: contextAnchor(event, element), view: null, origin: element });
      }}
    >
      <Show
        when={!store.editingViews()}
        fallback={
          <SidebarEditor renameId={renaming()} onDone={() => store.setEditingViews(false)} />
        }
      >
        <For each={sidebarSections()}>
          {(section) => (
            <div
              class="sidebar__group"
              classList={{ "sidebar__group--main": section.id === MAIN_SECTION }}
            >
              <Show when={section.id !== MAIN_SECTION}>
                <h2 class="sidebar__heading">{shownName(section)}</h2>
              </Show>
              <Show when={section.id !== MAIN_SECTION || section.views.length > 0}>
                <ul class="sidebar__list">
                  <For each={section.views}>
                    {(view) => (
                      <Show when={isPageId(view.id)} fallback={<ViewItem view={view} />}>
                        <PageItem pageKey={pageKeyOf(view.id)} name={view.name} />
                      </Show>
                    )}
                  </For>
                </ul>
              </Show>
            </div>
          )}
        </For>
        {/* Explore: an unsaved view that always opens fresh; stays at the bottom. */}
        <ul class="sidebar__list sidebar__explore">
          <li>
            <button
              type="button"
              class="nav-item nav-item--icon view-item"
              classList={{ "nav-item--active": store.page() === "library" && store.isExplore() }}
              aria-current={store.page() === "library" && store.isExplore() ? "page" : undefined}
              data-tooltip={tr("exploreTitle")}
              onClick={() => store.openExplore()}
            >
              <Compass class="icon" aria-hidden="true" />
              <span class="nav-item__text">{tr("explore")}</span>
            </button>
          </li>
        </ul>
      </Show>
      <Show when={menu()}>
        {(target) => (
          <Menu
            anchor={target().anchor}
            label={menuLabel(target().view)}
            entries={entries(target())}
            onClose={(returnFocus) => {
              const origin = target().origin;
              setMenu(null);
              if (returnFocus) origin?.focus();
            }}
          />
        )}
      </Show>
      <Show when={iconFor()}>
        {(target) => (
          <IconPicker
            anchor={target().anchor}
            selected={target().view.icon}
            onPick={(icon) => void store.setViewIcon(target().view.id, icon)}
            onClose={() => setIconFor(null)}
          />
        )}
      </Show>
    </nav>
  );
}
