import { For, Show } from "solid-js";
import { translator } from "../../i18n";
import { gameEdit } from "../../i18n/gameEdit";
import type { GameLink } from "../../bindings/GameLink";
import type { EditLink } from "../../bindings/EditLink";
import { shortUrl, sourceName } from "../../lib/editGame";
import { sourceName as storeName } from "../SourceIcon";

const tr = translator(gameEdit);

const nameOf = (id: string) => storeName(id);

/** Links: the user's own links (editable) and the stores' (which can be hidden). */
export function LinksSection(props: {
  ownLinks: GameLink[];
  onEditOwn: (index: number, link: GameLink) => void;
  onRemoveOwn: (index: number) => void;
  /** The links the stores gave the game. */
  links: EditLink[];
  isHidden: (url: string) => boolean;
  onToggleHidden: (url: string) => void;
  newLink: { name: string; url: string };
  onNewLink: (
    update: (link: { name: string; url: string }) => { name: string; url: string },
  ) => void;
  /** Index of the own link being edited; null: adding. */
  editing: number | null;
  onSubmit: (event: SubmitEvent) => void;
}) {
  return (
    <div class="edit-section">
      <p class="field__hint">{tr("linksHint")}</p>
      <ul class="edit-links">
        <For each={props.ownLinks}>
          {(link, index) => (
            <li class="edit-link">
              <div class="edit-link__text">
                <span>{link.name || shortUrl(link.url)}</span>
                <small class="muted">
                  {shortUrl(link.url)} · {tr("addedByYou")}
                </small>
              </div>
              <button
                type="button"
                class="btn btn--sm btn--ghost"
                onClick={() => props.onEditOwn(index(), link)}
              >
                {tr("edit")}
              </button>
              <button
                type="button"
                class="btn btn--sm btn--ghost"
                onClick={() => props.onRemoveOwn(index())}
              >
                {tr("remove")}
              </button>
            </li>
          )}
        </For>
        <For each={props.links}>
          {(entry) => (
            <li
              class="edit-link"
              classList={{ "edit-link--hidden": props.isHidden(entry.link.url) }}
            >
              <div class="edit-link__text">
                <span>
                  {entry.link.name}
                  <Show when={props.isHidden(entry.link.url)}>
                    <small class="muted"> ({tr("hiddenLink")})</small>
                  </Show>
                </span>
                <small class="muted">
                  {shortUrl(entry.link.url)} · {sourceName(entry.source, nameOf)}
                </small>
              </div>
              <button
                type="button"
                class="btn btn--sm btn--ghost"
                onClick={() => props.onToggleHidden(entry.link.url)}
              >
                {props.isHidden(entry.link.url) ? tr("show") : tr("hide")}
              </button>
            </li>
          )}
        </For>
      </ul>
      <form class="edit-links__add" onSubmit={props.onSubmit}>
        <input
          class="input"
          aria-label={tr("linkName")}
          placeholder={tr("name")}
          value={props.newLink.name}
          onInput={(event) => {
            const value = event.currentTarget.value;
            props.onNewLink((l) => ({ ...l, name: value }));
          }}
        />
        <input
          class="input"
          aria-label={tr("linkAddress")}
          placeholder="https://…"
          type="url"
          value={props.newLink.url}
          onInput={(event) => {
            const value = event.currentTarget.value;
            props.onNewLink((l) => ({ ...l, url: value }));
          }}
        />
        <button type="submit" class="btn">
          {props.editing === null ? tr("addLink") : tr("saveLink")}
        </button>
      </form>
    </div>
  );
}
