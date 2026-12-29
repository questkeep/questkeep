import Ellipsis from "@lucide/solid/icons/ellipsis";
import { For, Show } from "solid-js";
import type { Game } from "../../bindings/Game";
import type { GameCopy } from "../../bindings/GameCopy";
import { translator } from "../../i18n";
import { gamePage } from "../../i18n/gamePage";
import { copiesOf } from "../../lib/copies";
import { formatPlaytime } from "../../lib/format";
import { CategoryEditor } from "../CategoryEditor";
import { Card } from "../GameSections";
import type { PopoverAnchor } from "../Popover";
import { SourceIcon } from "../SourceIcon";
import { label } from "./copyName";
import { ariaBool } from "../../lib/ariaBool";

const tr = translator(gamePage);

/** The Library card: the game's categories, its store copies (with their menus) and install path. */
export function LibraryCard(props: {
  game: Game;
  /** The copy whose menu is open, if any. */
  openCopyId: string | null;
  /** Opens a copy's menu under its button, or closes it when it is open. */
  onToggleCopyMenu: (copy: GameCopy, anchor: PopoverAnchor) => void;
  /** Hands over a copy's menu button, which the menu returns focus to. */
  onCopyButton: (copyId: string, button: HTMLButtonElement) => void;
}) {
  const copies = () => copiesOf(props.game);
  const combined = () => copies().length > 1;
  const copyState = (copy: GameCopy, index: number) =>
    [
      copy.installed ? tr("installed") : tr("notInstalled"),
      combined() && index === 0 ? tr("preferred") : null,
      combined() && copy.playtimeSeconds > 0 ? formatPlaytime(copy.playtimeSeconds) : null,
    ]
      .filter((part) => part !== null)
      .join(" · ");

  return (
    <Card title={tr("library")} order={8}>
      <h4 class="details-card__subtitle">{tr("categories")}</h4>
      <CategoryEditor game={props.game} />
      <h4 class="details-card__subtitle">{combined() ? tr("stores") : tr("store")}</h4>
      <ul class="copies" aria-label={tr("stores")}>
        <For each={copies()}>
          {(copy, index) => (
            <li class="copies__row">
              <SourceIcon source={copy.source} />
              <span class="copies__name">{label(copy)}</span>
              <span class="copies__state">{copyState(copy, index())}</span>
              <Show when={combined()}>
                <button
                  ref={(el) => props.onCopyButton(copy.id, el)}
                  type="button"
                  class="icon-btn icon-btn--small"
                  aria-label={tr("actionsOf", { name: label(copy) })}
                  data-tooltip={tr("storeActions")}
                  aria-haspopup="menu"
                  aria-expanded={ariaBool(props.openCopyId === copy.id)}
                  onClick={(event) => {
                    const rect = event.currentTarget.getBoundingClientRect();
                    props.onToggleCopyMenu(copy, { rect, align: "end" });
                  }}
                >
                  <Ellipsis class="icon" aria-hidden="true" />
                </button>
              </Show>
            </li>
          )}
        </For>
      </ul>
      <Show when={props.game.installDir}>
        {(dir) => (
          <p class="details__path" data-tooltip={dir()}>
            {dir()}
          </p>
        )}
      </Show>
    </Card>
  );
}
