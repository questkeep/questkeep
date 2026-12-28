import ChevronDown from "@lucide/solid/icons/chevron-down";
import Ellipsis from "@lucide/solid/icons/ellipsis";
import Eye from "@lucide/solid/icons/eye";
import EyeOff from "@lucide/solid/icons/eye-off";
import Pencil from "@lucide/solid/icons/pencil";
import Star from "@lucide/solid/icons/star";
import { createEffect, createSignal, onSettled, Show } from "solid-js";
import type { Game } from "../../bindings/Game";
import { translator } from "../../i18n";
import { gamePage } from "../../i18n/gamePage";
import { updateGame } from "../../lib/actions";
import { type ActionWidths, planActionRow } from "../../lib/actionRow";
import { exactWidth, FIT_SLACK, gapOf, rowSpace } from "../../lib/detailsLayout";
import { formatPlaytime, formatRelativeDate } from "../../lib/format";
import { CompletionPicker } from "../CompletionPicker";
import { GameActionButtons } from "../GameActionButtons";
import { ariaBool } from "../../lib/ariaBool";

const tr = translator(gamePage);

/**
 * The action row: Play with the game's tools beside it, the stats, and the Favorite, Hide, Edit
 * and "…" buttons. It measures itself and folds buttons into menus when they would wrap.
 */
export function ActionRow(props: {
  game: Game;
  /** The player count; a change of it changes what the row holds. */
  players: number | null | undefined;
  /** Whether Play starts the game (else it installs). */
  playable: boolean;
  running: boolean;
  /** Whether the arrow next to Play (other stores, launch profiles) is shown. */
  hasPlayMenu: boolean;
  onPlay: () => void;
  onInstall: () => void;
  storeMenuOpen: boolean;
  moreMenuOpen: boolean;
  onToggleStoreMenu: (button: HTMLButtonElement | undefined) => void;
  onToggleMoreMenu: (button: HTMLButtonElement | undefined) => void;
  /** Hand over the menus' buttons, which they return focus to. */
  onStoreMenuButton: (button: HTMLButtonElement) => void;
  onMoreButton: (button: HTMLButtonElement) => void;
  /** Favorite, Hide and Edit live in the "…" menu: beside the stats they would wrap alone. */
  compactTools: boolean;
  onCompactTools: (compact: boolean) => void;
  onEdit: () => void;
  run: (work: () => Promise<string | null>) => Promise<void>;
}) {
  let actionsRow: HTMLDivElement | undefined;
  let toolsBox: HTMLDivElement | undefined;
  let metaBox: HTMLDivElement | undefined;
  let launchBox: HTMLDivElement | undefined;
  let playSplit: HTMLDivElement | undefined;
  /** The tool and script buttons' widths, named and as icons (measured by them). */
  let actionWidths: ActionWidths = { labels: [], icons: [], more: 0 };
  /** How the action buttons are drawn: named or as icons, and how many before their "…". */
  const [actionPlan, setActionPlan] = createSignal({ labels: true, shown: 2 });
  /** The "…" button's width, for the folded block. */
  let moreWidth = 0;
  /** The tool buttons' width with all of them shown, measured while they are. */
  let fullToolsWidth = 0;
  let storeMenuButton: HTMLButtonElement | undefined;
  let moreButton: HTMLButtonElement | undefined;

  /** Folds the tool buttons into "…" when, with all of them, they would wrap onto a line alone. */
  /**
   * Plans the action row: the tool buttons named or as icons (the rest under their "…"), and
   * Favorite, Hide and Edit folded into the header's "…" when they would wrap.
   */
  function fitTools() {
    if (!actionsRow || !toolsBox || !metaBox || !launchBox || !playSplit) return;
    if (!props.compactTools) {
      fullToolsWidth = exactWidth(toolsBox);
      if (moreButton) moreWidth = exactWidth(moreButton);
    }
    const available = rowSpace(actionsRow);
    // Not laid out (hidden, or a test without layout): nothing to fold.
    if (available <= 0) return;
    // Play at its smallest (it grows when there is room), with its store arrow.
    const playParts = [...playSplit.children].map((child) =>
      child.classList.contains("btn--play")
        ? Math.max(Number.parseFloat(getComputedStyle(child).minWidth) || 0, exactWidth(child))
        : exactWidth(child),
    );
    const play =
      playParts.reduce((sum, width) => sum + width, 0) +
      gapOf(playSplit) * Math.max(0, playParts.length - 1);
    // The stats wrap by themselves; what counts is their width on one line.
    const stats = metaBox.querySelector("dl");
    const statWidths = stats ? [...stats.children].map(exactWidth) : [];
    const statsWidth =
      statWidths.reduce((sum, width) => sum + width, 0) +
      (stats ? gapOf(stats) : 0) * Math.max(0, statWidths.length - 1);
    const metaGap = gapOf(metaBox);
    const items = 4 + actionWidths.labels.length;
    const plan = planActionRow({
      play,
      actions: actionWidths,
      launchGap: gapOf(launchBox),
      metaFull: statsWidth + metaGap + fullToolsWidth,
      metaFolded: statsWidth + metaGap + moreWidth,
      row: available - FIT_SLACK * items,
      gap: gapOf(actionsRow),
      narrow: getComputedStyle(launchBox).flexBasis === "100%",
    });
    setActionPlan({ labels: plan.labels, shown: plan.shown });
    props.onCompactTools(plan.foldMeta);
  }

  onSettled(() => {
    fitTools();
    const observer = new ResizeObserver(() => fitTools());
    if (actionsRow) {
      const head = actionsRow.closest(".details__head");
      if (head) observer.observe(head);
      observer.observe(actionsRow);
      for (const child of actionsRow.children) observer.observe(child);
    }
    return () => observer.disconnect();
  });
  // Another game, or the player count arriving, changes what the row holds.
  createEffect(
    () => [props.game.id, props.game.kind, props.players],
    () => {
      requestAnimationFrame(fitTools);
    },
    { defer: true },
  );

  return (
    <div class="details__actions" ref={(el) => (actionsRow = el)}>
      {/* Play with the game's tools and action scripts beside it. */}
      <div class="details__launch" ref={(el) => (launchBox = el)}>
        <div class="play-split" ref={(el) => (playSplit = el)}>
          <Show
            when={props.playable}
            fallback={
              <button
                type="button"
                class="btn btn--primary btn--play"
                onClick={() => props.onInstall()}
              >
                {tr("install")}
              </button>
            }
          >
            <button
              type="button"
              class="btn btn--primary btn--play"
              disabled={props.running}
              onClick={() => props.onPlay()}
            >
              {props.running ? tr("running") : tr(props.game.kind === "app" ? "start" : "play")}
            </button>
          </Show>
          <Show when={props.hasPlayMenu}>
            <button
              ref={(el) => {
                storeMenuButton = el;
                props.onStoreMenuButton(el);
              }}
              type="button"
              class="btn btn--primary play-split__more"
              aria-label={tr("chooseHowToPlay")}
              data-tooltip={tr("playWithOther")}
              aria-haspopup="menu"
              aria-expanded={ariaBool(props.storeMenuOpen)}
              onClick={() => props.onToggleStoreMenu(storeMenuButton)}
            >
              <ChevronDown class="icon" aria-hidden="true" />
            </button>
          </Show>
        </div>
        <GameActionButtons
          game={props.game}
          labels={actionPlan().labels}
          shown={actionPlan().shown}
          onMeasure={(widths) => {
            actionWidths = widths;
            fitTools();
          }}
        />
      </div>

      {/* Stats and buttons wrap as one block, so the buttons never sit on a line alone. */}
      <div class="details__meta" ref={(el) => (metaBox = el)}>
        <dl class="details__stats">
          <div class="details__stat">
            <dt>{tr("lastPlayed")}</dt>
            <dd>{formatRelativeDate(props.game.lastPlayed)}</dd>
          </div>
          <div class="details__stat">
            <dt>{tr("playtime")}</dt>
            <dd>{formatPlaytime(props.game.playtimeSeconds)}</dd>
          </div>
          <Show when={props.game.kind === "game"}>
            <div class="details__stat">
              <dt>{tr("status")}</dt>
              <dd>
                <CompletionPicker game={props.game} />
              </dd>
            </div>
          </Show>
        </dl>

        <div class="details__tools" ref={(el) => (toolsBox = el)}>
          <Show when={!props.compactTools}>
            <button
              type="button"
              class={["toggle-btn", { "toggle-btn--on": props.game.favorite }]}
              aria-pressed={ariaBool(props.game.favorite)}
              aria-label={tr("favorite")}
              data-tooltip={props.game.favorite ? tr("removeFavorite") : tr("addFavorite")}
              onClick={() =>
                void props.run(() => updateGame(props.game.id, { favorite: !props.game.favorite }))
              }
            >
              <Star class="icon icon--filled-when-on" aria-hidden="true" />
            </button>
            <button
              type="button"
              class={["toggle-btn", { "toggle-btn--on": props.game.hidden }]}
              aria-pressed={ariaBool(props.game.hidden)}
              aria-label={tr("hidden")}
              data-tooltip={props.game.hidden ? tr("showInLibrary") : tr("hideFromLibrary")}
              onClick={() =>
                void props.run(() => updateGame(props.game.id, { hidden: !props.game.hidden }))
              }
            >
              <Show when={props.game.hidden} fallback={<Eye class="icon" aria-hidden="true" />}>
                <EyeOff class="icon" aria-hidden="true" />
              </Show>
            </button>
            <button
              type="button"
              class="toggle-btn"
              aria-haspopup="dialog"
              aria-label={tr("edit")}
              data-tooltip={tr("editTitle")}
              onClick={() => props.onEdit()}
            >
              <Pencil class="icon" aria-hidden="true" />
            </button>
          </Show>
          <button
            ref={(el) => {
              moreButton = el;
              props.onMoreButton(el);
            }}
            type="button"
            class="toggle-btn"
            aria-label={tr("moreActions")}
            data-tooltip={tr("moreActions")}
            aria-haspopup="menu"
            aria-expanded={ariaBool(props.moreMenuOpen)}
            onClick={() => props.onToggleMoreMenu(moreButton)}
          >
            <Ellipsis class="icon" aria-hidden="true" />
          </button>
        </div>
      </div>
    </div>
  );
}
