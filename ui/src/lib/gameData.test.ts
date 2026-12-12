import { describe, expect, it } from "vitest";
import type { GameListItem } from "../bindings/GameListItem";
import { makeGame } from "../test-utils";
import { isFullGame } from "./gameData";

describe("isFullGame", () => {
  it("tells a whole game from a list entry", () => {
    const game = makeGame();
    const item: Partial<typeof game> = { ...game };
    for (const key of ["description", "notes", "links", "fieldSources", "extra"] as const) {
      delete item[key];
    }
    expect(isFullGame(game)).toBe(true);
    expect(isFullGame(item as GameListItem)).toBe(false);
  });
});
