import type { LibraryFilter, SystemFilter } from "../activity";

/** What the Activity page shows when a way in opens it (a filter, the System part). */
export interface ActivityRequest {
  /** Counts requests, so asking for the same filter again still applies it. */
  seq: number;
  tab: "library" | "system";
  library: Partial<LibraryFilter>;
  system: Partial<SystemFilter>;
  /** Names for the scope filters: the game's, the batch's ("Steam · 14:02"). */
  gameName?: string;
  batchLabel?: string;
}

/** What "Save as new view" asks for. */
export interface NewViewInput {
  name: string;
  icon: string;
  sectionId: string;
}

/** A plugin page is `plugin:<plugin id>/<page id>` (an extension's `ui.addPage`). */
export type Page = "home" | "statistics" | "activity" | "library" | "settings" | `plugin:${string}`;

export interface Toast {
  id: number;
  kind: "info" | "error";
  message: string;
  /** A button on the toast (e.g. "Review"). */
  action?: { label: string; run: () => void };
}
