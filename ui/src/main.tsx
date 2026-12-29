import { render } from "@solidjs/web";
import { App } from "./App";
import { LoadBoundary } from "./components/LoadError";
import { ThemeEditorWindow } from "./ThemeEditorWindow";
import { installFocusRing } from "./lib/focusRing";
import { isEditorWindow } from "./lib/themeEditorWindow";
import { applyCachedAppearance } from "./lib/themes";
import "./theme.css";
import "./app.css";

// Before the first paint: the theme the last run ended with (the saved settings follow).
applyCachedAppearance();
installFocusRing();

const root = document.getElementById("root");
if (root) {
  // An error that no boundary takes stops every update of the page for good; pages and dialogs
  // have their own, this one is for the frame around them. Retry loads the page again.
  render(
    () => (
      <LoadBoundary name="Questkeep" onRetry={() => window.location.reload()}>
        {isEditorWindow() ? <ThemeEditorWindow /> : <App />}
      </LoadBoundary>
    ),
    root,
  );
}
