import { Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import { createResource } from "../lib/resource";
import type { Game } from "../bindings/Game";
import * as api from "../lib/api";
import { errorMessage } from "../lib/errors";
import { store } from "../lib/store";

/**
 * Loads a game with all its data (list entries leave the long fields out) and then shows
 * `children` with it, e.g. the Edit dialog opened from a list's context menu. A failure is
 * reported like other errors and ends with `onError`.
 */
export function FullGame(props: {
  id: string;
  onError: () => void;
  children: (game: Game) => JSX.Element;
}) {
  const [game] = createResource(
    () => props.id,
    (id) =>
      Promise.resolve()
        .then(() => api.getGame(id))
        .catch((error: unknown) => {
          store.pushToast("error", errorMessage(error));
          props.onError();
          return undefined;
        }),
  );
  return <Show when={game()}>{(loaded) => props.children(loaded())}</Show>;
}
