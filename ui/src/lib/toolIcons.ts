import { convertFileSrc } from "@tauri-apps/api/core";
import type { Accessor } from "solid-js";
import { createResource } from "./resource";
import type { GameListItem } from "../bindings/GameListItem";
import { toolIcons } from "./api";
import { store } from "./store";

/**
 * The pictures of a game's tools, by tool id: the picked icon, else the program's icon or the
 * link's favicon. Asked again when the game changes and when a favicon arrives.
 */
export function createToolIcons(game: Accessor<GameListItem>): Accessor<Map<string, string>> {
  const [icons] = createResource(
    // A string key: a fresh copy of the same game loads nothing again (saving tools reports a
    // change of the game, which counts up its version).
    () => {
      const id = game().id;
      return JSON.stringify([id, store.gameVersion(id), store.siteIconsVersion()]);
    },
    (key) => {
      const [id, , version] = JSON.parse(key) as [string, number, number];
      return Promise.resolve()
        .then(() => toolIcons(id))
        .then(
          (files) =>
            new Map(
              (files ?? []).map((file) => [
                file.toolId,
                `${convertFileSrc(file.path)}?v=${version}`,
              ]),
            ),
        )
        .catch(() => new Map<string, string>());
    },
  );
  return () => icons() ?? new Map<string, string>();
}
