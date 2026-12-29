import Copy from "@lucide/solid/icons/copy";
import { Show } from "solid-js";
import type { Game } from "../../bindings/Game";
import { translator } from "../../i18n";
import { gamePage } from "../../i18n/gamePage";
import { gameSessions } from "../../i18n/gameSessions";
import { formatDate, formatReleaseDate, formatSize } from "../../lib/format";
import { Card } from "../GameSections";
import type { PopoverAnchor } from "../Popover";
import { Fact } from "./Fact";
import { ariaBool } from "../../lib/ariaBool";

const tr = translator(gamePage);
const trSessions = translator(gameSessions);

/** The Details card: release, people, platforms, version, size, play count and the game's ID. */
export function FactsCard(props: {
  game: Game;
  /** Whether the ID's copy menu is open. */
  idMenuOpen: boolean;
  onToggleIdMenu: (anchor: PopoverAnchor) => void;
  /** Hands over the ID button, which the menu returns focus to. */
  onIdButton: (button: HTMLButtonElement) => void;
  onEditSessions: () => void;
}) {
  const released = () => formatReleaseDate(props.game.releaseDate);
  return (
    <Card title={tr("details")} order={7}>
      <dl class="facts">
        <Show when={released()}>
          {(text) => (
            <>
              <dt>{tr("released")}</dt>
              <dd>{text()}</dd>
            </>
          )}
        </Show>
        <Fact
          label="developer"
          plural="developers"
          field="developer"
          values={props.game.developers}
        />
        <Fact
          label="publisher"
          plural="publishers"
          field="publisher"
          values={props.game.publishers}
        />
        <Fact label="series" field="series" values={props.game.series} />
        <Fact label="platform" plural="platforms" field="platform" values={props.game.platforms} />
        <Fact label="gameMode" plural="gameModes" field="gameMode" values={props.game.gameModes} />
        <Fact
          label="perspective"
          plural="perspectives"
          field="perspective"
          values={props.game.perspectives}
        />
        <Fact label="region" plural="regions" field="region" values={props.game.regions} />
        <Fact label="theme" plural="themes" field="theme" values={props.game.themes} />
        <Fact
          label="ageRating"
          plural="ageRatings"
          field="ageRating"
          values={props.game.ageRatings}
        />
        <Show when={props.game.version}>
          {(version) => (
            <>
              <dt>{tr("version")}</dt>
              <dd>{version()}</dd>
            </>
          )}
        </Show>
        <Show when={props.game.installSize}>
          {(size) => (
            <>
              <dt>{tr("installSize")}</dt>
              <dd>{formatSize(size())}</dd>
            </>
          )}
        </Show>
        <dt>{tr("dateAdded")}</dt>
        <dd>{formatDate(props.game.dateAdded)}</dd>
        <dt>{tr("playCount")}</dt>
        <dd>
          {props.game.playCount}{" "}
          <button type="button" class="link-btn" onClick={() => props.onEditSessions()}>
            {trSessions("edit")}
          </button>
        </dd>
        <dt>{tr("gameId")}</dt>
        <dd class="game-id">
          <code class="game-id__value" data-tooltip={props.game.id}>
            {props.game.id}
          </code>
          <button
            ref={(el) => props.onIdButton(el)}
            type="button"
            class="icon-btn icon-btn--small"
            aria-label={tr("copyGameId")}
            data-tooltip={tr("copyGameId")}
            aria-haspopup="menu"
            aria-expanded={ariaBool(props.idMenuOpen)}
            onClick={(event) => {
              const rect = event.currentTarget.getBoundingClientRect();
              props.onToggleIdMenu({ rect, align: "start" });
            }}
          >
            <Copy class="icon" aria-hidden="true" />
          </button>
        </dd>
      </dl>
    </Card>
  );
}
