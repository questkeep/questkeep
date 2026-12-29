import { createEffect, createMemo, createSignal, Show } from "solid-js";
import type { Game } from "../../bindings/Game";
import { translator } from "../../i18n";
import { gamePage } from "../../i18n/gamePage";
import { isLongText } from "../../lib/detailsLayout";
import { Card } from "../GameSections";
import { ChipGroup } from "./ChipGroup";
import { ariaBool } from "../../lib/ariaBool";

const tr = translator(gamePage);

/** The About card: the description (clamped until expanded) and the genre, feature and tag chips. */
export function AboutCard(props: { game: Game }) {
  const [descriptionOpen, setDescriptionOpen] = createSignal(false);
  const gameId = createMemo(() => props.game.id);
  createEffect(
    gameId,
    () => {
      setDescriptionOpen(false);
    },
    { defer: true },
  );

  const hasChips = () =>
    props.game.genres.length + props.game.features.length + props.game.tags.length > 0;
  const description = () => props.game.description?.trim() ?? "";
  return (
    <Show when={description() !== "" || hasChips()}>
      <Card title={tr("about")} order={1} class="details-card--about">
        <Show when={description() !== ""}>
          <div class="description">
            <p
              class={[
                "description__text",
                {
                  "description__text--clamped": isLongText(description()) && !descriptionOpen(),
                },
              ]}
            >
              {description()}
            </p>
            <Show when={isLongText(description())}>
              <button
                type="button"
                class="link-btn"
                aria-expanded={ariaBool(descriptionOpen())}
                onClick={() => setDescriptionOpen((open) => !open)}
              >
                {descriptionOpen() ? tr("showLess") : tr("showMore")}
              </button>
            </Show>
          </div>
        </Show>
        <ChipGroup label={tr("genres")} field="genre" values={props.game.genres} />
        <ChipGroup label={tr("features")} field="feature" values={props.game.features} />
        <ChipGroup label={tr("tags")} field="tag" values={props.game.tags} plain />
      </Card>
    </Show>
  );
}
