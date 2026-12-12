import type { GameListItem } from "../bindings/GameListItem";
import type { SortField } from "../bindings/SortField";

/**
 * Up to this many changed games are read one by one (by id) and patched into the open view's
 * list; more (a store scan, a bulk edit) reload the whole view.
 */
export const PATCH_LIMIT = 100;

/** What decides a game's place in a list sorted by `sort` (the core sorts by name last). */
function sortKey(game: GameListItem, sort: SortField): string {
  const field = (): unknown => {
    switch (sort) {
      case "name":
        return null;
      case "lastPlayed":
        return game.lastPlayed;
      case "playtime":
        return game.playtimeSeconds;
      case "dateAdded":
        return game.dateAdded;
      case "releaseDate":
        return game.releaseDate;
      case "playCount":
        return game.playCount;
      case "criticScore":
        return game.criticScore;
      case "communityScore":
        return game.communityScore;
      case "userScore":
        return game.userScore;
      case "timeToBeat":
        return game.timeToBeat;
      case "installSize":
        return game.installSize;
      case "completionStatus":
        return game.completionStatus;
      case "developer":
        return game.developers[0] ?? null;
      case "publisher":
        return game.publishers[0] ?? null;
      case "series":
        return game.series[0] ?? null;
    }
  };
  return JSON.stringify([field(), game.sortingName, game.name]);
}

/**
 * Puts the changed games into the open view's list without reloading it.
 *
 * `changed` are the ids an event named (games or store copies); `matching` is what the view's
 * query returned for them (the entries that still belong in the view). A listed entry that
 * changed is replaced in place, or left out when it no longer matches. Returns `null` when the
 * list must be reloaded instead: a game joins the view, or one moved within its sort order.
 */
export function patchList(
  list: readonly GameListItem[],
  changed: readonly string[],
  matching: readonly GameListItem[],
  sort: SortField,
): GameListItem[] | null {
  const ids = new Set(changed);
  const fresh = new Map(matching.map((game) => [game.id, game]));
  const listed = new Set(list.map((game) => game.id));
  for (const game of matching) if (!listed.has(game.id)) return null;
  const next: GameListItem[] = [];
  for (const game of list) {
    const touched = ids.has(game.id) || game.copies.some((copy) => ids.has(copy.id));
    if (!touched) {
      next.push(game);
      continue;
    }
    const update = fresh.get(game.id);
    if (!update) continue;
    if (sortKey(update, sort) !== sortKey(game, sort)) return null;
    next.push(update);
  }
  return next;
}
