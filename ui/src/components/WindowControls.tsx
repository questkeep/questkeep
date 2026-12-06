import Copy from "lucide-solid/icons/copy";
import Minus from "lucide-solid/icons/minus";
import Square from "lucide-solid/icons/square";
import X from "lucide-solid/icons/x";
import { createSignal, onCleanup, onMount, Show } from "solid-js";
import { translator } from "../i18n";
import { shellTitleBar } from "../i18n/shellTitleBar";
import * as api from "../lib/api";

const tr = translator(shellTitleBar);

/**
 * The window buttons of a window without a native frame (`decorations: false`): minimize,
 * maximize or restore, close. Left out of the tab order like native caption buttons; Win+Up/Down
 * and Alt+F4 remain their keys. `onClose` replaces closing the window directly (the theme editor
 * asks about unsaved changes first).
 */
export function WindowControls(props: { onClose?: () => void }) {
  const [maximized, setMaximized] = createSignal(false);

  const sync = () =>
    void Promise.resolve(api.isWindowMaximized())
      .then((value) => setMaximized(value === true))
      .catch(() => {});

  onMount(() => {
    sync();
    const unlisten = api.onWindowResized(sync);
    onCleanup(() => {
      void Promise.resolve(unlisten)
        .then((fn) => fn?.())
        .catch(() => {});
    });
  });

  return (
    <div class="titlebar__controls">
      <button
        type="button"
        class="titlebar__button"
        tabIndex={-1}
        aria-label={tr("minimize")}
        data-tooltip={tr("minimize")}
        onClick={() => void api.minimizeWindow()}
      >
        <Minus class="titlebar__icon" aria-hidden="true" />
      </button>
      <button
        type="button"
        class="titlebar__button"
        tabIndex={-1}
        aria-label={maximized() ? tr("restore") : tr("maximize")}
        data-tooltip={maximized() ? tr("restore") : tr("maximize")}
        onClick={() => void api.toggleMaximizeWindow()}
      >
        <Show
          when={maximized()}
          fallback={<Square class="titlebar__icon titlebar__icon--small" aria-hidden="true" />}
        >
          <Copy
            class="titlebar__icon titlebar__icon--small titlebar__icon--mirrored"
            aria-hidden="true"
          />
        </Show>
      </button>
      <button
        type="button"
        class="titlebar__button titlebar__button--close"
        tabIndex={-1}
        aria-label={tr("close")}
        data-tooltip={tr("close")}
        onClick={() => (props.onClose ? props.onClose() : void api.closeWindow())}
      >
        <X class="titlebar__icon" aria-hidden="true" />
      </button>
    </div>
  );
}
