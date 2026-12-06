import GripVertical from "lucide-solid/icons/grip-vertical";
import Plus from "lucide-solid/icons/plus";
import Trash from "lucide-solid/icons/trash";
import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import type { LibraryView } from "../bindings/LibraryView";
import type { ViewSection } from "../bindings/ViewSection";
import { translator } from "../i18n";
import { librarySidebar } from "../i18n/librarySidebar";
import { knownPages, sidebarSections } from "../lib/sidebarKnown";
import { isPageId, MAIN_SECTION, pageKeyOf } from "../lib/sidebarPages";
import { store } from "../lib/store";
import {
  applyDrop,
  dropTargetAt,
  nudgeSection,
  nudgeView,
  type DropTarget,
  type EditRow,
  shownName,
} from "../lib/views";
import { IconPicker } from "./IconPicker";
import type { PopoverAnchor } from "./Popover";
import { SidebarPageIcon } from "./SidebarPageIcon";
import { ViewIcon } from "./ViewIcon";

const tr = translator(librarySidebar);

type Dragged = { kind: "section" | "view"; id: string };

/** A name field that saves on Enter or when it loses focus, and reverts on Escape. */
function NameInput(props: {
  value: string;
  label: string;
  class?: string;
  ref?: (el: HTMLInputElement) => void;
  onSave: (name: string) => void;
}) {
  let input: HTMLInputElement | undefined;
  const save = () => {
    const name = input?.value.trim() ?? "";
    if (name === "" || name === props.value) {
      if (input) input.value = props.value;
      return;
    }
    props.onSave(name);
  };
  return (
    <input
      ref={(el) => {
        input = el;
        props.ref?.(el);
      }}
      class={`edit-row__name ${props.class ?? ""}`}
      value={props.value}
      aria-label={props.label}
      spellcheck={false}
      onBlur={save}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          event.preventDefault();
          save();
        } else if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          if (input) input.value = props.value;
        }
      }}
    />
  );
}

/** Puts the keyboard focus on a row's name (a field's text is selected). */
function select(el: HTMLElement | undefined) {
  el?.focus();
  if (el instanceof HTMLInputElement) el.select();
}

/**
 * The sidebar in edit mode: drag the handles (or press Alt+Up/Down) to reorder views and
 * sections, rename in place, change icons, delete, add sections. Every change is saved at once.
 */
export function SidebarEditor(props: { renameId: string | null; onDone: () => void }) {
  const [dragged, setDragged] = createSignal<Dragged | null>(null);
  const [drop, setDrop] = createSignal<DropTarget | null>(null);
  const [confirmSection, setConfirmSection] = createSignal<string | null>(null);
  const [iconFor, setIconFor] = createSignal<{ view: LibraryView; anchor: PopoverAnchor } | null>(
    null,
  );
  // What takes the focus after a keyboard move: a name field, or the label of a page.
  const nameInputs = new Map<string, HTMLElement>();
  // The sidebar as shown: the main section, then the views' sections, pages placed in them.
  const sections = sidebarSections;

  let list: HTMLDivElement | undefined;
  let focusAfterLoad: string | null = null;

  onMount(() => {
    const id = props.renameId;
    queueMicrotask(() => {
      select(id ? nameInputs.get(id) : undefined);
    });
  });

  function rows(): EditRow[] {
    if (!list) return [];
    return [...list.querySelectorAll<HTMLElement>("[data-edit-row]")].map((el) => {
      const rect = el.getBoundingClientRect();
      return {
        kind: el.dataset.kind === "section" ? "section" : "view",
        sectionId: el.dataset.section ?? "",
        index: Number(el.dataset.index),
        middle: rect.top + rect.height / 2,
      };
    });
  }

  function startDrag(event: PointerEvent, item: Dragged) {
    if (event.button !== 0) return;
    event.preventDefault();
    setDragged(item);
    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp, { once: true });
  }

  function onPointerMove(event: PointerEvent) {
    const item = dragged();
    if (!item) return;
    const all = sections();
    const target = dropTargetAt(
      rows(),
      all.map((s) => s.id),
      Object.fromEntries(all.map((s) => [s.id, s.views.length])),
      item.kind,
      event.clientY,
    );
    // The main section stays first and holds pages only.
    if (target?.kind === "section" && target.index < 1) setDrop({ kind: "section", index: 1 });
    else if (target?.kind === "view" && target.sectionId === MAIN_SECTION && !isPageId(item.id)) {
      setDrop(null);
    } else {
      setDrop(target);
    }
  }

  function onPointerUp() {
    window.removeEventListener("pointermove", onPointerMove);
    const item = dragged();
    const target = drop();
    setDragged(null);
    setDrop(null);
    if (item && target) {
      void store.arrangeSidebar(applyDrop(sections(), item, target), knownPages());
    }
  }

  onCleanup(() => {
    window.removeEventListener("pointermove", onPointerMove);
    window.removeEventListener("pointerup", onPointerUp);
  });

  /** Alt+Up/Down moves the row; focus stays on the moved row's name. */
  function onRowKeyDown(event: KeyboardEvent, item: Dragged) {
    if (!event.altKey || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) return;
    event.preventDefault();
    const direction = event.key === "ArrowUp" ? -1 : 1;
    const all = sections();
    const next =
      item.kind === "view"
        ? nudgeView(all, item.id, direction)
        : nudgeSection(all, item.id, direction);
    void store.arrangeSidebar(next, knownPages()).then(() => select(nameInputs.get(item.id)));
  }

  const showsLine = (target: DropTarget) => {
    const current = drop();
    if (!current || current.kind !== target.kind) return false;
    if (current.kind === "section" && target.kind === "section") {
      return current.index === target.index;
    }
    return (
      current.kind === "view" &&
      target.kind === "view" &&
      current.sectionId === target.sectionId &&
      current.index === target.index
    );
  };

  async function addSection() {
    const id = await store.createSection(tr("newSection"));
    if (id) {
      focusAfterLoad = id;
      queueMicrotask(() => {
        select(focusAfterLoad ? nameInputs.get(focusAfterLoad) : undefined);
        focusAfterLoad = null;
      });
    }
  }

  function deleteSection(section: ViewSection) {
    if (section.views.length > 0 && confirmSection() !== section.id) {
      setConfirmSection(section.id);
      return;
    }
    setConfirmSection(null);
    void store.deleteSection(section.id);
  }

  const handle = (label: string, item: () => Dragged) => (
    <span
      class="edit-row__handle"
      data-tooltip={tr("dragToMove")}
      aria-hidden="true"
      onPointerDown={(event) => startDrag(event, item())}
    >
      <GripVertical class="icon" />
      <span class="visually-hidden">{label}</span>
    </span>
  );

  return (
    <div class="sidebar-editor" classList={{ "sidebar-editor--dragging": dragged() !== null }}>
      <div class="sidebar-editor__bar">
        <span>{tr("editingViews")}</span>
        <button type="button" class="btn btn--primary btn--small" onClick={() => props.onDone()}>
          {tr("done")}
        </button>
      </div>
      <div class="sidebar-editor__list" ref={(el) => (list = el)}>
        <For each={sections()}>
          {(section, sectionIndex) => (
            <>
              <Show when={showsLine({ kind: "section", index: sectionIndex() })}>
                <div class="edit-row__drop" />
              </Show>
              <div
                class="edit-row edit-row--section"
                classList={{ "edit-row--dragged": dragged()?.id === section.id }}
                data-edit-row
                data-kind="section"
                data-section={section.id}
                data-index={sectionIndex()}
                onKeyDown={(event) => onRowKeyDown(event, { kind: "section", id: section.id })}
              >
                <Show
                  when={section.id !== MAIN_SECTION}
                  fallback={
                    <span class="edit-row__name edit-row__name--section edit-row__name--fixed">
                      {tr("mainSection")}
                    </span>
                  }
                >
                  {handle(tr("move", { name: shownName(section) }), () => ({
                    kind: "section",
                    id: section.id,
                  }))}
                  <NameInput
                    value={shownName(section)}
                    label={tr("sectionName")}
                    class="edit-row__name--section"
                    ref={(el) => nameInputs.set(section.id, el)}
                    onSave={(name) => void store.renameSection(section.id, name)}
                  />
                  <button
                    type="button"
                    class="icon-btn icon-btn--small edit-row__delete"
                    aria-label={tr("deleteSectionLabel", { name: shownName(section) })}
                    data-tooltip={tr("deleteSection")}
                    onClick={() => deleteSection(section)}
                  >
                    <Trash class="icon" aria-hidden="true" />
                  </button>
                </Show>
              </div>
              <Show when={confirmSection() === section.id}>
                <div class="edit-row__confirm" role="alert">
                  <span>
                    {tr("confirmDelete", { name: shownName(section), count: section.views.length })}
                  </span>
                  <div class="edit-row__confirm-actions">
                    <button
                      type="button"
                      class="btn btn--small"
                      onClick={() => setConfirmSection(null)}
                    >
                      {tr("cancel")}
                    </button>
                    <button
                      type="button"
                      class="btn btn--small btn--danger-solid"
                      onClick={() => deleteSection(section)}
                    >
                      {tr("delete")}
                    </button>
                  </div>
                </div>
              </Show>
              <For each={section.views}>
                {(view, viewIndex) => (
                  <>
                    <Show
                      when={showsLine({ kind: "view", sectionId: section.id, index: viewIndex() })}
                    >
                      <div class="edit-row__drop" />
                    </Show>
                    <div
                      class="edit-row"
                      classList={{ "edit-row--dragged": dragged()?.id === view.id }}
                      data-edit-row
                      data-kind="view"
                      data-section={section.id}
                      data-index={viewIndex()}
                      onKeyDown={(event) => onRowKeyDown(event, { kind: "view", id: view.id })}
                    >
                      {handle(tr("move", { name: shownName(view) }), () => ({
                        kind: "view",
                        id: view.id,
                      }))}
                      <Show
                        when={!isPageId(view.id)}
                        fallback={
                          <>
                            <span class="icon-btn icon-btn--small edit-row__page-icon">
                              <SidebarPageIcon pageKey={pageKeyOf(view.id)} />
                            </span>
                            <NameInput
                              value={view.name}
                              label={tr("pageName")}
                              ref={(el) => nameInputs.set(view.id, el)}
                              onSave={(name) =>
                                void store.renamePage(pageKeyOf(view.id), name, knownPages())
                              }
                            />
                          </>
                        }
                      >
                        <button
                          type="button"
                          class="icon-btn icon-btn--small"
                          aria-label={tr("changeIconOf", { name: shownName(view) })}
                          data-tooltip={tr("changeIcon")}
                          onClick={(event) => {
                            const rect = event.currentTarget.getBoundingClientRect();
                            setIconFor({ view, anchor: { rect, align: "start" } });
                          }}
                        >
                          <ViewIcon name={view.icon} />
                        </button>
                        <NameInput
                          value={shownName(view)}
                          label={tr("viewName")}
                          ref={(el) => nameInputs.set(view.id, el)}
                          onSave={(name) => void store.renameView(view.id, name)}
                        />
                        <button
                          type="button"
                          class="icon-btn icon-btn--small edit-row__delete"
                          aria-label={tr("deleteViewLabel", { name: shownName(view) })}
                          data-tooltip={tr("deleteView")}
                          onClick={() => void store.deleteView(view.id)}
                        >
                          <Trash class="icon" aria-hidden="true" />
                        </button>
                      </Show>
                    </div>
                  </>
                )}
              </For>
              <Show
                when={showsLine({
                  kind: "view",
                  sectionId: section.id,
                  index: section.views.length,
                })}
              >
                <div class="edit-row__drop" />
              </Show>
              <Show when={section.views.length === 0}>
                <p class="edit-row__empty">
                  {section.id === MAIN_SECTION ? tr("dragPagesHere") : tr("dragViewsHere")}
                </p>
              </Show>
            </>
          )}
        </For>
        <Show when={showsLine({ kind: "section", index: sections().length })}>
          <div class="edit-row__drop" />
        </Show>
        <button type="button" class="sidebar-editor__add" onClick={() => void addSection()}>
          <Plus class="icon" aria-hidden="true" /> {tr("newSection")}
        </button>
      </div>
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
    </div>
  );
}
