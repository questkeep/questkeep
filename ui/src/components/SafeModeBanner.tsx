import { Show } from "solid-js";
import { translator } from "../i18n";
import { safeMode } from "../i18n/safeMode";
import { isSafeMode } from "../lib/safeMode";
import { store } from "../lib/store";

const tr = translator(safeMode);

/** Shown on every page while Questkeep runs in safe mode, so it is never a surprise. */
export function SafeModeBanner() {
  return (
    <Show when={isSafeMode()}>
      <div class="safe-banner" role="status">
        <span class="safe-banner__text">{tr("banner")}</span>
        <button
          type="button"
          class="btn safe-banner__button"
          onClick={() => store.showSettingsSection("plugins")}
        >
          {tr("managePlugins")}
        </button>
      </div>
    </Show>
  );
}
