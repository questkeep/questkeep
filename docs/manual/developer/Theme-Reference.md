# Theme reference

How Questkeep's look is put together, the variables a theme can set, theme parameters and the
rules for theme plugins. New to themes? Start with the [tutorial](./Tutorial-Theme-Plugin.md).

## How a theme reaches the page

- Every visual value of the interface is a CSS custom property named `--qk-*`, defined in
  [`ui/src/theme.css`](https://github.com/questkeep/questkeep/blob/main/ui/src/theme.css). The
  app's own CSS uses nothing else. `theme.css` is also the palette of the default theme
  ("Questkeep") for light and dark.
- `<html>` carries `data-scheme="light"` or `"dark"` (the Mode setting, "System" resolved) and
  `data-theme="<theme id>"`.
- A theme is CSS that overrides variables in rules on `:root[data-theme="<id>"]`, with
  `[data-scheme="light"]` / `[data-scheme="dark"]` for values that differ per mode:

  ```css
  :root[data-theme="my-theme"][data-scheme="dark"] {
    --qk-color-bg: #131a23;
    --qk-color-text: #e3eaf2;
  }
  :root[data-theme="my-theme"][data-scheme="light"] {
    --qk-color-bg: #edf1f5;
    --qk-color-text: #17212c;
  }
  :root[data-theme="my-theme"] {
    --qk-radius-scale: 0.5;
  }
  ```

- Only the active theme's CSS is on the page, in one `<style>` after the app's own style sheets.
  A theme may also contain ordinary rules (`:root[data-theme="my-theme"] .btn { … }`) for what
  variables cannot do.
- Whatever a theme leaves out keeps the default theme's value for that mode.

## Variables

There are about 400 variables. The groups below are the ones themes usually touch; `theme.css`
lists all of them with comments, and the theme editor (**Customize…** on any theme) shows them
grouped, searchable, with their current values.

### Surfaces and text (set these for both modes)

| Variable | Used for |
|---|---|
| `--qk-color-bg` | Window background |
| `--qk-color-surface` | Panels, sidebar, cards |
| `--qk-color-surface-raised` | Menus, dialogs, popovers |
| `--qk-color-surface-hover`, `--qk-color-surface-active` | Hovered, pressed or selected rows and buttons |
| `--qk-color-border` | Lines and input borders |
| `--qk-color-text`, `-text-muted`, `-text-faint` | Text, secondary text, least important text |
| `--qk-color-cover-bg` | Behind covers while they load |
| `--qk-color-scrollbar` | Scrollbar thumbs |
| `--qk-color-backdrop`, `--qk-color-overlay` | Behind dialogs |

### Accent

| Variable | Notes |
|---|---|
| `--qk-color-accent` | Defaults to `var(--qk-param-accent, …)`: a theme with an `accent` color parameter needs no CSS for it. |
| `--qk-color-accent-contrast` | Text on the accent; from the parameter's `-contrast` value (dark or white by luminance). |
| `--qk-accent-soft-mix` | How much accent goes into soft accent backgrounds (default 20%). |

Hover shades, soft backgrounds, focus rings and the statistics heat map (`--qk-color-heat-1` …
`-4`) are derived from the accent with `color-mix()`. Override a derived variable only if the
result doesn't suit your palette.

### Status, charts, cards

| Group | Variables |
|---|---|
| Status | `--qk-color-danger`, `-danger-soft`, `-success`, `-success-soft`, `-warn`, `-warn-soft`, `-warn-border`, `-warn-hover`, `-star` (favorites), `-running`, `-play`, `-play-hover` |
| Time to beat | `--qk-color-ttb-main`, `-ttb-extra`, `-ttb-complete` |
| Script output | The 16 terminal colors scripts can use (ANSI escape codes): `--qk-color-ansi-black`, `-ansi-red`, `-ansi-green`, `-ansi-yellow`, `-ansi-blue`, `-ansi-magenta`, `-ansi-cyan`, `-ansi-white` and the same with `-ansi-bright-` (`--qk-color-ansi-bright-red` …); `--qk-ansi-dim-opacity` for dimmed text |
| Statistics | `--qk-color-series-1` … `-6`, `-series-other`, `--qk-color-heat-0`, `--qk-color-drive-games`, `-drive-other`, `-drive-free` |
| Game cards | `--qk-color-tile-outline`, `-tile-date-bg`, `-tile-title-fade`, `-tile-quick-scrim`, `--qk-color-title-on-cover`, `--qk-color-hero-button`, `-hero-button-hover` |
| Placeholder covers | `--qk-placeholder-saturation`, `-light-from`, `-light-to`, `-hue-shift` |
| Shadows | `--qk-shadow-tile`, `-tile-hover`, `-panel`, `-dialog`, `-badge`, `-toast`, `-popover`, `-tooltip` |

### Shape, spacing, typography, motion

| Variable | Default | Notes |
|---|---|---|
| `--qk-space-scale` | `1` | Scales `--qk-space-1` … `-6` (4, 8, 12, 16, 24, 32 px) |
| `--qk-radius-scale` | `1` | Scales `--qk-radius-sm`, `-md`, `-lg` (4, 8, 12 px) and tile corners |
| `--qk-font-scale` | `1` | Scales every `--qk-font-size-*` |
| `--qk-font-family`, `--qk-font-mono` | Segoe UI / system-ui; Cascadia Mono | |
| `--qk-font-size-xs` … `-xl`, `-title` | 11 … 20, 28 px | |
| `--qk-font-weight-normal`, `-medium`, `-bold` | 400, 500, 600 | |
| `--qk-letter-spacing-caps` | `0.06em` | For text in capitals |
| `--qk-duration-fast`, `-normal`, `--qk-easing` | 120 ms, 200 ms | |

### Component sizes (advanced)

`--qk-sidebar-width`, `--qk-titlebar-height`, `--qk-topbar-height`, `--qk-details-width`,
`--qk-tile-min-width`, `--qk-tile-radius` and many more. Some of these are **read by scripts**
(row heights, grid metrics, panel widths): keep them plain lengths (`240px`), not `var()` or
`calc()` expressions, or layout maths break.

Dropdowns (the app's own select control; its list is styled like the menus) have these:

| Variable | Default | Notes |
|---|---|---|
| `--qk-select-min-width` | `160px` | The list is at least as wide as its button, within these two limits |
| `--qk-select-max-width` | `480px` | |
| `--qk-select-chevron-size` | `14px` | The arrow on the button |
| `--qk-select-icon-size` | `16px` | An option's own icon (a store or app icon), in the button and the list |

## Parameters

A theme can offer options, shown under the theme picker in Settings → Appearance ("&lt;Name&gt;
options"):

```json
"params": [
  { "key": "accent", "label": "Accent color", "type": "color",
    "default": { "light": "#0f6f96", "dark": "#6cc5e8" } },
  { "key": "density", "label": "Spacing", "type": "number",
    "default": 1, "min": 0.75, "max": 1.5, "step": 0.05 },
  { "key": "sidebar", "label": "Sidebar", "type": "select", "default": "left", "advanced": true,
    "options": [{ "value": "left", "label": "Left" }, { "value": "right", "label": "Right" }] },
  { "key": "glow", "label": "Glow", "hint": "Covers get a glowing edge.", "type": "toggle",
    "default": true }
]
```

| `type` | Extra fields | What the CSS gets |
|---|---|---|
| `color` | `default`: a hex color or `{ "light", "dark" }` | `--qk-param-<key>`; `--qk-param-<key>-contrast` (dark or white text that reads on it) |
| `number` | `default`, `min`, `max`, optional `step`, `unit` | `--qk-param-<key>`: the number with its unit (`1.2`, `240px`) |
| `select` | `default`, `options: [{ value, label }]` | `--qk-param-<key>`: the value; attribute `data-param-<key>="<value>"` |
| `toggle` | `default`: `true`/`false` | `--qk-param-<key>`: `1`/`0`; attribute `data-param-<key>="1"`/`"0"` |

Every parameter has `key` (letters, digits and dashes), `label`, and optionally `hint` and
`advanced: true` (shown under "Advanced"). The values are set on `<html>`; what they mean is up to
the theme's CSS:

```css
:root[data-theme="my-theme"] {
  --qk-space-scale: var(--qk-param-density, 1);
}
:root[data-theme="my-theme"][data-param-glow="1"] {
  --qk-shadow-tile-hover: 0 0 0 1px var(--qk-color-accent), 0 0 24px var(--qk-color-accent);
}
```

Users can reset one parameter or all of them. The values are saved per theme, so switching
themes and back keeps them. Labels in plugin themes are shown as written (not translated).

## Theme plugins

A plugin lists its themes in `themes` in [`plugin.json`](./Plugin-Manifest-Reference.md#themes).

- **Ids.** The theme id must be the plugin's id or start with it and `-`, must not be a built-in
  theme's id (`questkeep`, `midnight`, `fjord`, `ember`, `forest`, `orchid`, `contrast`,
  `console`) and must not start with `user-` (user themes from the editor).
- **Files.** Relative `url(…)` in the CSS (`url("fonts/arcade.woff2")`, `url(../img/bg.png)`) is
  resolved against the CSS file's folder and loaded from the plugin. A `url()` may point only at
  the plugin's own files (relative), `data:` and `#id`; every other reference (`https:`,
  absolute paths, files of other plugins or of the app) is dropped. `@font-face` and
  `@keyframes` work. `@import` does nothing: put everything into one file.
- **Size.** At most 1 MiB of CSS per theme.
- **Live reload.** With **Reload on change**, saving the CSS or `plugin.json` replaces the theme in
  place within a moment; the chosen theme and its parameter values stay. User themes based on it
  follow.
- **When the plugin goes away** (disabled, removed), its themes go too. If one was chosen, the
  default theme shows until it is back; the choice and parameters are kept.
- **Problems** (an invalid entry, a taken id, a missing or unreadable file) skip that theme and
  are listed in the plugin's row in Settings → Plugins, e.g. *Theme "Dusk" could not be loaded:
  the CSS file is larger than 1 MiB*. Other themes of the plugin still load.

## The theme editor and exported themes

The theme editor (Settings → Appearance → **Create theme…** or **Customize…**) builds a *user
theme*: a base theme plus variable overrides per mode and custom CSS, saved as
`<data>/themes/user-<name>.json`. **Export as plugin…** writes a complete theme plugin
(`plugin.json` + `theme.css`) that no longer depends on the base theme. That's a quick way to
start a hand-written theme: export, then keep editing the files.

In the editor's custom CSS, rules are nested inside `:root[data-theme="<id>"] { … }`, so write
plain selectors (`.btn { … }`) and `&[data-scheme="dark"] .tile { … }` for one mode. Because of
the nesting, `@keyframes`, `@font-face` and `@import` don't work there (they do in plugin themes,
except `@import`). There, `url()` works only with `data:` addresses (and `#id`); other addresses are dropped.

## Accessibility

Keep text readable: at least **4.5:1** contrast for `text`, `text-muted` and `text-faint` on the
surfaces, and for the accent contrast text on the accent. The built-in themes and the example
theme are tested for this in the repository (`ui/src/themes/themes.test.ts`,
`ui/src/lib/pluginThemes.test.ts`); the same rules are a good bar for yours.

## Stability

Variables are the stable interface: their names don't change without notice. The app's class
names (`.app`, `.sidebar`, `.titlebar`, …) are not: rules that use them may need adjusting after a
Questkeep update.
