import { defineConfig } from "vitepress";

// Set by the docs workflow: the folder this version is served from on questkeep.github.io
// ("/main/", "/v0.10/") and its name for the version selector. Local builds use "/" and "dev".
const base = process.env.DOCS_BASE ?? "/";
const version = process.env.DOCS_VERSION ?? "dev";

/**
 * Heading ids as GitHub makes them (lowercase, punctuation dropped, spaces to dashes), so anchors
 * from the wiki days and links from issues keep working.
 */
function slugify(text: string): string {
  return text
    .trim()
    .toLowerCase()
    .replace(/<[^>]*>/g, "")
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .replace(/\s/g, "-");
}

export default defineConfig({
  title: "Questkeep",
  description: "User and developer manual of Questkeep, the game library manager and launcher.",
  lang: "en",
  base,
  cleanUrls: true,
  lastUpdated: false,
  head: [["link", { rel: "icon", type: "image/svg+xml", href: `${base}logo.svg` }]],
  markdown: {
    anchor: { slugify },
  },
  vite: {
    define: {
      __DOCS_VERSION__: JSON.stringify(version),
    },
  },
  themeConfig: {
    logo: "/logo.svg",
    search: { provider: "local" },
    outline: { level: [2, 3] },
    nav: [
      { text: "User manual", link: "/user/User-Manual", activeMatch: "^/user/" },
      { text: "Developer manual", link: "/developer/Developer-Manual", activeMatch: "^/developer/" },
      { text: "Download", link: "https://github.com/questkeep/questkeep/releases/latest" },
    ],
    socialLinks: [{ icon: "github", link: "https://github.com/questkeep/questkeep" }],
    editLink: {
      pattern: "https://github.com/questkeep/questkeep/edit/main/docs/manual/:path",
      text: "Suggest a change to this page",
    },
    footer: {
      message:
        'Questkeep is free software under the MIT license. <a href="https://github.com/questkeep/questkeep/issues/new/choose">Report a problem</a>',
    },
    sidebar: {
      "/user/": [
        { text: "User manual", link: "/user/User-Manual" },
        {
          text: "Getting started",
          items: [
            { text: "Installation", link: "/user/Installation" },
            { text: "First steps", link: "/user/First-Steps" },
            { text: "Connecting your stores", link: "/user/Stores" },
          ],
        },
        {
          text: "Your library",
          items: [
            { text: "Browsing your library", link: "/user/Browsing-Your-Library" },
            { text: "Search and filters", link: "/user/Search-and-Filters" },
            { text: "Playing and the game page", link: "/user/Game-Page" },
            { text: "Starting games from outside", link: "/user/Links-and-Command-Line" },
            { text: "Command line (qk)", link: "/user/Command-Line-qk" },
            { text: "Managing games", link: "/user/Managing-Games" },
            { text: "Game scripts", link: "/user/Game-Scripts" },
            { text: "Categories", link: "/user/Categories" },
            { text: "Statistics", link: "/user/Statistics" },
            { text: "Activity", link: "/user/Activity" },
          ],
        },
        {
          text: "Making it yours",
          items: [
            { text: "Tray and startup", link: "/user/Tray-and-Startup" },
            { text: "Notifications", link: "/user/Notifications" },
            { text: "Appearance and themes", link: "/user/Appearance-and-Themes" },
            { text: "Using plugins", link: "/user/Using-Plugins" },
          ],
        },
        {
          text: "Reference",
          items: [
            { text: "Settings", link: "/user/Settings-Reference" },
            { text: "Keyboard shortcuts", link: "/user/Keyboard-Shortcuts" },
            { text: "Backups and data", link: "/user/Backups-and-Data" },
            { text: "Troubleshooting", link: "/user/Troubleshooting" },
          ],
        },
      ],
      "/developer/": [
        { text: "Developer manual", link: "/developer/Developer-Manual" },
        { text: "Plugin basics", link: "/developer/Plugin-Basics" },
        {
          text: "Tutorials",
          items: [
            { text: "Your first theme", link: "/developer/Tutorial-Theme-Plugin" },
            { text: "Your first extension", link: "/developer/Tutorial-Extension-Plugin" },
            { text: "Your first store", link: "/developer/Tutorial-Store-Plugin" },
            { text: "A store for a real launcher", link: "/developer/Tutorial-Store-Plugin-Advanced" },
          ],
        },
        {
          text: "Reference",
          items: [
            { text: "plugin.json", link: "/developer/Plugin-Manifest-Reference" },
            { text: "Extension API", link: "/developer/Extension-API-Reference" },
            { text: "Store plugin API", link: "/developer/Store-Plugin-API-Reference" },
            { text: "Themes and variables", link: "/developer/Theme-Reference" },
          ],
        },
        {
          text: "Shipping",
          items: [
            { text: "Debugging plugins", link: "/developer/Debugging-Plugins" },
            { text: "Publishing plugins", link: "/developer/Publishing-Plugins" },
          ],
        },
        {
          text: "Working on Questkeep",
          items: [
            { text: "Building from source", link: "/developer/Building-From-Source" },
            { text: "Architecture", link: "/developer/Architecture-Overview" },
            { text: "Contributing", link: "/developer/Contributing" },
            { text: "Adding a built-in store", link: "/developer/Adding-a-Built-in-Store" },
          ],
        },
      ],
    },
  },
});
