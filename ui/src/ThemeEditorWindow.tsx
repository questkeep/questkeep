import { createSignal, onCleanup, onSettled, Show } from "solid-js";
import { Toasts } from "./components/Toasts";
import { ThemeEditor } from "./components/ThemeEditor";
import { TooltipLayer } from "./components/Tooltip";
import { setLanguage } from "./i18n";
import * as api from "./lib/api";
import { syncPluginThemes } from "./lib/pluginThemes";
import { themeEditor } from "./lib/themeEditor";
import { decodeState } from "./lib/themeEditorWindow";
import { applyAppearance } from "./lib/themes";
import { loadUserThemes } from "./lib/userThemeStore";

/**
 * The page of the theme editor's own window (`?window=theme-editor`): just the editor, filling the
 * window. It loads what the editor needs (the saved appearance, the user and plugin themes), takes
 * over the state the main window handed it, and the main window shows the draft.
 */
export function ThemeEditorWindow() {
  const [ready, setReady] = createSignal(false);
  onCleanup(themeEditor.connectWindow());
  onSettled(() => {
    void (async () => {
      try {
        const settings = await api.getSettings();
        setLanguage(settings.language);
        applyAppearance(settings.appearance);
      } catch {
        // The default appearance stays.
      }
      await loadUserThemes().catch(() => undefined);
      await syncPluginThemes(await api.listPlugins().catch(() => []));
      const state = decodeState(await api.takeThemeEditorState().catch(() => null));
      if (state) {
        themeEditor.restore(state);
        setReady(true);
      } else {
        await api.closeThemeEditorWindow().catch(() => undefined);
      }
    })();
  });
  return (
    <div class="theme-editor-window">
      <Show when={ready() && themeEditor.isOpen()}>
        <ThemeEditor />
      </Show>
      <Toasts />
      <TooltipLayer />
    </div>
  );
}
