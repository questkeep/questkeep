import type { Game } from "../bindings/Game";
import type { GameListItem } from "../bindings/GameListItem";

/**
 * Whether a game has all its data (from `getGame`), not only what a list entry has. Lists carry
 * entries without the long fields (description, notes, links, ...); the details panel and the
 * Edit dialog need the whole game.
 */
export function isFullGame(game: GameListItem | Game): game is Game {
  return "fieldSources" in game;
}
