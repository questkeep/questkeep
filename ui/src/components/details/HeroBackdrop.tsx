import Users from "lucide-solid/icons/users";
import { Show } from "solid-js";
import type { Game } from "../../bindings/Game";
import { intlLocale, translator } from "../../i18n";
import { gamePage } from "../../i18n/gamePage";
import { copiesOf } from "../../lib/copies";
import { SourceIcons, storeNames } from "../SourceIcon";

const tr = translator(gamePage);

/** The background art with the stores and the player count in its top corners. */
export function HeroBackdrop(props: {
  game: Game;
  /** The background image, or null when there is none (or it failed to load). */
  src: string | null;
  players: number | null | undefined;
  onError: () => void;
}) {
  const combined = () => copiesOf(props.game).length > 1;
  return (
    // Without a background the space stays, so the cover keeps its place between games.
    <div class="details__hero" classList={{ "details__hero--empty": props.src === null }}>
      <Show when={props.src}>
        {(src) => <img src={src()} alt="" draggable={false} onError={() => props.onError()} />}
      </Show>
      {/* The stores and the player count sit in the background's top corners. */}
      <p
        class="details__badge details__badge--stores"
        data-tooltip={combined() ? tr("stores") : tr("store")}
      >
        <SourceIcons game={props.game} />
        <span>{storeNames(props.game)}</span>
      </p>
      <Show when={props.players}>
        {(count) => (
          <p
            class="details__badge details__badge--players"
            data-tooltip={tr("playingNow")}
            aria-label={`${tr("playingNow")}: ${count().toLocaleString(intlLocale())}`}
          >
            <Users class="icon" aria-hidden="true" />
            <span class="players-dot" aria-hidden="true" />
            {count().toLocaleString(intlLocale())}
          </p>
        )}
      </Show>
    </div>
  );
}
