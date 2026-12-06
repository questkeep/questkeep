import { render } from "solid-js/web";
import { App } from "./App";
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
  render(() => (isEditorWindow() ? <ThemeEditorWindow /> : <App />), root);
}
