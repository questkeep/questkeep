import { Match, Show, Switch } from "solid-js";
import { translator } from "../../i18n";
import { gameEdit } from "../../i18n/gameEdit";
import type { Game } from "../../bindings/Game";
import type { ImageSlot } from "../../bindings/ImageSlot";
import { store } from "../../lib/store";
import { Cover } from "../Cover";
import { imageSrc } from "../ImagePicker";

const tr = translator(gameEdit);

/** The shown address of a game's image, fresh after it changed. */
export function urlOf(game: Game, slot: ImageSlot): string | null {
  if (slot === "cover") return store.coverUrl(game);
  if (slot === "logo") return store.logoUrl(game);
  return slot === "icon" ? store.iconUrl(game) : store.backgroundUrl(game);
}

/** One image row of the Images section. */
export function ImageRow(props: {
  game: Game;
  slot: ImageSlot;
  title: string;
  hint: string;
  path: string | null;
  /** A change waiting for Save: the new image's file or URL, or null when it goes. */
  draft: string | null | undefined;
  user: boolean;
  onChoose: () => void;
  onPick: () => void;
  onRemove: () => void;
}) {
  return (
    <div class={`image-row image-row--${props.slot}`}>
      <div class="image-row__frame">
        <Switch>
          <Match when={typeof props.draft === "string" && props.draft}>
            {(draft) => (
              <Show
                when={props.slot === "cover"}
                fallback={<img class="image-row__img" src={imageSrc(draft())} alt="" />}
              >
                {/* Framed like the saved cover below, so picking doesn't change how it looks. */}
                <div class="image-row__cover">
                  <img class="cover cover--image" src={imageSrc(draft())} alt="" />
                </div>
              </Show>
            )}
          </Match>
          <Match when={props.draft === null}>
            <span class="muted">{tr("none")}</span>
          </Match>
          <Match when={true}>
            <Show
              when={props.slot === "cover"}
              fallback={
                <Show when={props.path} fallback={<span class="muted">{tr("none")}</span>}>
                  {(path) => (
                    <img
                      class="image-row__img"
                      src={urlOf(props.game, props.slot) ?? imageSrc(path())}
                      alt=""
                    />
                  )}
                </Show>
              }
            >
              <div class="image-row__cover">
                <Cover game={props.game} />
              </div>
            </Show>
          </Match>
        </Switch>
      </div>
      <div class="image-row__info">
        <b>{props.title}</b>
        <span class="field__hint">
          {props.hint} {props.user ? tr("chosenByYou") : ""}
        </span>
        <div class="image-row__buttons">
          <button type="button" class="btn" onClick={() => props.onChoose()}>
            {tr("chooseFile")}
          </button>
          <button type="button" class="btn" onClick={() => props.onPick()}>
            {tr("pickImage")}
          </button>
          <button
            type="button"
            class="btn btn--ghost"
            disabled={
              props.slot === "icon"
                ? !props.user
                : props.draft === undefined
                  ? props.path === null
                  : props.draft === null
            }
            onClick={() => props.onRemove()}
          >
            {props.slot === "icon" ? tr("reset") : tr("remove")}
          </button>
        </div>
      </div>
    </div>
  );
}
