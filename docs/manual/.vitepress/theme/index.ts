import { h } from "vue";
import type { Theme } from "vitepress";
import DefaultTheme from "vitepress/theme";
import "./style.css";
import VersionBanner from "./VersionBanner.vue";
import VersionSwitcher from "./VersionSwitcher.vue";

export default {
  extends: DefaultTheme,
  Layout: () =>
    h(DefaultTheme.Layout, null, {
      "nav-bar-content-after": () => h(VersionSwitcher, { place: "bar" }),
      "nav-screen-content-after": () => h(VersionSwitcher, { place: "screen" }),
      "doc-before": () => h(VersionBanner),
    }),
} satisfies Theme;
