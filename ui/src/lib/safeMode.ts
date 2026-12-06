/**
 * Safe mode: Questkeep was started with `--safe-mode` (or the user accepted it after repeated
 * restarts). Plugins are off and the default theme shows, whatever the settings say. The shell
 * puts the flag on the window before the page loads, so the first paint already knows.
 */
declare global {
  interface Window {
    questkeepSafeMode?: boolean;
  }
}

export function isSafeMode(): boolean {
  return typeof window !== "undefined" && window.questkeepSafeMode === true;
}
