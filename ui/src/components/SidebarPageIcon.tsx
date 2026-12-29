import ChartColumn from "@lucide/solid/icons/chart-column";
import House from "@lucide/solid/icons/house";
import Puzzle from "@lucide/solid/icons/puzzle";
import { Match, Show, Switch } from "solid-js";
import { pages } from "../lib/extensions/registry";
import { ExtensionIcon } from "./ExtensionIcon";

/** The icon of a sidebar page: the built-in ones, or the plugin's own (a puzzle piece if none). */
export function SidebarPageIcon(props: { pageKey: string }) {
  return (
    <Switch
      fallback={
        <Show
          when={pages().find((entry) => entry.key === props.pageKey)?.page.icon}
          fallback={<Puzzle class="icon" aria-hidden="true" />}
        >
          {(svg) => <ExtensionIcon svg={svg()} />}
        </Show>
      }
    >
      <Match when={props.pageKey === "home"}>
        <House class="icon" aria-hidden="true" />
      </Match>
      <Match when={props.pageKey === "statistics"}>
        <ChartColumn class="icon" aria-hidden="true" />
      </Match>
    </Switch>
  );
}
