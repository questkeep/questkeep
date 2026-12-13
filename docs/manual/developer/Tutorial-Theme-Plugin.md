# Tutorial: your first theme

In this tutorial you build **Lagoon**, a theme with deep teal surfaces in dark mode and sandy
ones in light mode. Along the way it gets three options for the user (an accent color, how round
the corners are, and a wave pattern in the title bar) and ships an image file of its own.

You need nothing but a text editor and Questkeep 0.6 or newer. No programming.

> **The quick way:** Questkeep has a theme editor built in (Settings → Appearance → **Create
> theme…**). You can build a theme there by clicking, then use **Export as plugin…** to get a
> plugin folder like the one in this tutorial. Writing a theme by hand, as here, gives you
> everything the editor can do plus files, several themes per plugin and options for the user.
> See [Appearance and themes](../user/Appearance-and-Themes.md) for the editor.

**What you will learn**

- how a theme reaches the page (`data-theme`, `data-scheme`, `--qk-*` variables),
- the light and dark palette,
- theme options (parameters) of every type,
- files of the plugin in CSS (`url(…)`),
- live reloading while you edit.

---

## 1. How themes work

Every color, size and spacing of Questkeep's interface is a CSS custom property whose name starts
with `--qk-`, for example `--qk-color-bg` (the window background) or `--qk-radius-scale` (how
round corners are). The app's own CSS uses nothing but these variables.

Questkeep puts two attributes on the page's `<html>` element:

```html
<html data-theme="lagoon" data-scheme="dark">
```

- `data-theme` is the id of the chosen theme,
- `data-scheme` is `light` or `dark` (the **Mode** setting, with "System" already resolved).

A theme is a CSS file whose rules start with `:root[data-theme="<its id>"]` and override
variables. Only the chosen theme's CSS is on the page, but writing every rule against the
theme's id keeps it from ever leaking into another theme.

## 2. Create the plugin folder

Make a folder anywhere, for example `Documents/lagoon-theme`, with this `plugin.json`:

```json
{
  "id": "lagoon-theme",
  "name": "Lagoon Theme",
  "version": "0.1.0",
  "description": "Deep teal water by night, warm sand by day.",
  "author": "Your name",
  "apiVersion": 1,
  "themes": [
    {
      "id": "lagoon-theme",
      "name": "Lagoon",
      "description": "Deep teal water by night, warm sand by day.",
      "css": "theme.css"
    }
  ]
}
```

- The plugin's `id` identifies the plugin: lowercase letters, digits and dashes.
- The theme's `id` becomes the value of `data-theme`. It must be the plugin's id or start with
  it and a dash, so one plugin can bring several themes (`lagoon-theme`, `lagoon-theme-night`, …).
- `css` is the theme's CSS file, relative to the plugin folder.

## 3. The palette

Create `theme.css` next to it. Start with the surfaces and the text, once per mode:

```css
/* Lagoon: dark mode */
:root[data-theme="lagoon-theme"][data-scheme="dark"] {
  --qk-color-bg: #071a1f;
  --qk-color-surface: #0b242a;
  --qk-color-surface-raised: #102f37;
  --qk-color-surface-hover: #163b44;
  --qk-color-surface-active: #1f4c57;
  --qk-color-border: #1c4049;
  --qk-color-text: #e2f4f3;
  --qk-color-text-muted: #9cc3c2;
  --qk-color-text-faint: #82b0af;
  --qk-color-cover-bg: #051216;
  --qk-color-scrollbar: #1f4c57;
}

/* Lagoon: light mode */
:root[data-theme="lagoon-theme"][data-scheme="light"] {
  --qk-color-bg: #f6efe3;
  --qk-color-surface: #fbf6ec;
  --qk-color-surface-raised: #ffffff;
  --qk-color-surface-hover: #eee3cf;
  --qk-color-surface-active: #e2d3b8;
  --qk-color-border: #dccdb2;
  --qk-color-text: #10282d;
  --qk-color-text-muted: #3f5a5e;
  --qk-color-text-faint: #526a6d;
  --qk-color-cover-bg: #e9dec9;
  --qk-color-scrollbar: #cdbd9f;
}
```

These nine colors are the ones every theme should set for both modes:

| Variable | Used for |
|---|---|
| `--qk-color-bg` | The window background behind everything |
| `--qk-color-surface` | Panels, the sidebar, cards |
| `--qk-color-surface-raised` | Things above surfaces: menus, dialogs, popovers |
| `--qk-color-surface-hover`, `--qk-color-surface-active` | Hovered and pressed or selected rows and buttons |
| `--qk-color-border` | Lines between areas, input borders |
| `--qk-color-text`, `--qk-color-text-muted`, `--qk-color-text-faint` | Normal, secondary and least important text |

Everything you leave out keeps the default theme's value for that mode. The full list (about 400
variables, grouped and commented) is in
[`ui/src/theme.css`](https://github.com/questkeep/questkeep/blob/main/ui/src/theme.css); the
[Theme reference](./Theme-Reference.md) gives an overview.

> **Keep it readable.** Text should have a contrast of at least **4.5:1** against the surfaces
> it is on. Questkeep's built-in themes are tested for that. Any WCAG contrast checker works;
> check `text`, `text-muted` and `text-faint` against `bg`, `surface` and `surface-raised`.

## 4. Install it and turn on live reload

1. Open Questkeep, go to **Settings → Plugins** and click **Install from folder…**. Choose your
   `lagoon-theme` folder.
2. The install dialog shows the plugin's name, version and that it brings a theme. Click
   **Install**.
3. In the plugin's row, turn on **Reload on change**.
4. Click **Open Appearance** (or go to **Settings → Appearance**) and choose **Lagoon**. It is
   marked "Plugin: Lagoon Theme".

![Settings → Appearance with Lagoon chosen](../images/tutorial-theme-installed.png)

From now on, every time you save `theme.css` or `plugin.json`, Questkeep copies the folder again
and replaces the theme in place, usually within a second. Try it: change `--qk-color-bg` in dark
mode and save. Switch **Mode** between Light and Dark to check both palettes.

## 5. An accent color the user can pick

The accent is the color of selected items, primary buttons, links and focus rings. Questkeep
derives all of its shades (hover, soft backgrounds, the statistics heat map) from one variable,
and that variable reads a theme option named `accent` by itself. So an accent option needs **no
CSS**, only a parameter in `plugin.json`:

```json
"themes": [
  {
    "id": "lagoon-theme",
    "name": "Lagoon",
    "description": "Deep teal water by night, warm sand by day.",
    "css": "theme.css",
    "params": [
      {
        "key": "accent",
        "label": "Accent color",
        "type": "color",
        "default": { "light": "#086863", "dark": "#3fd0c4" }
      }
    ]
  }
]
```

Save. Under the theme picker, **Lagoon options** now shows **Accent color** with a color picker.
The default can be one color or, as here, one per mode. The text on accent-colored buttons
switches between dark and white by itself, depending on how light the chosen color is.

## 6. More options: a number and a select

Parameters reach your CSS in two ways:

- **always** as a custom property `--qk-param-<key>` on `<html>`,
- for `select` and `toggle` parameters **also** as an attribute `data-param-<key>="<value>"`, so
  whole rules can be switched on and off.

Add two more parameters after `accent`:

```json
{
  "key": "roundness",
  "label": "Roundness",
  "hint": "How round corners of buttons, covers and dialogs are.",
  "type": "number",
  "default": 1.5,
  "min": 0,
  "max": 3,
  "step": 0.25
},
{
  "key": "titlebar",
  "label": "Title bar",
  "type": "select",
  "default": "waves",
  "advanced": true,
  "options": [
    { "value": "plain", "label": "Plain" },
    { "value": "waves", "label": "Waves" }
  ]
}
```

Use them in `theme.css`:

```css
/* Both modes: values that are not colors */
:root[data-theme="lagoon-theme"] {
  /* Corners scale with --qk-radius-scale; 1 is the default theme. */
  --qk-radius-scale: var(--qk-param-roundness, 1.5);
}
```

The `select` with `"advanced": true` appears under **Advanced** in the options. Its rule comes in
the next step, together with the file it needs.

| `type` | Extra fields | Your CSS gets |
|---|---|---|
| `color` | `default`: a hex color, or `{ "light": …, "dark": … }` | `--qk-param-<key>` and `--qk-param-<key>-contrast` (dark or white text that reads on it) |
| `number` | `default`, `min`, `max`, optional `step` and `unit` (`"px"`, `"%"`, …) | `--qk-param-<key>`: the number with its unit |
| `select` | `default`, `options: [{ "value", "label" }]` | `--qk-param-<key>` and `data-param-<key>="<value>"` |
| `toggle` | `default`: `true` or `false` | `--qk-param-<key>`: `1` or `0`, and `data-param-<key>="1"` or `"0"` |

Every parameter can have a `hint` (a line of help) and `advanced: true`.

## 7. A file of the plugin: the wave pattern

Themes can ship fonts and images. Make a folder `assets` and save this as `assets/waves.svg`:

```xml
<svg xmlns="http://www.w3.org/2000/svg" width="80" height="16" viewBox="0 0 80 16">
  <path d="M0 8 Q 10 0 20 8 T 40 8 T 60 8 T 80 8" fill="none" stroke="#3fd0c4" stroke-opacity="0.18" stroke-width="2"/>
</svg>
```

Reference it with a relative `url(…)`. Questkeep resolves it against the folder of the CSS file
and loads it from the plugin:

```css
:root[data-theme="lagoon-theme"][data-param-titlebar="waves"] .titlebar {
  background-image: url("assets/waves.svg");
  background-repeat: repeat-x;
  background-position: left bottom;
}
```

Switch **Title bar** between Plain and Waves in the options to see the rule come and go.

Rules like this one go beyond variables: they use the app's class names (`.titlebar`,
`.sidebar`, `.app`, …). That works, and it is how a theme can even move things around (the
`example-theme` in the repository moves the sidebar to the right with three rules), but class
names are not a stable interface the way variables are: after a Questkeep update, such a rule may
need adjusting. Prefer variables wherever one exists.

> **Limits.** The CSS file can be at most 1 MiB. `@import` does nothing: put
> everything into one CSS file. `@font-face` and `@keyframes` do work. `url()` may point only at
> the plugin's own files (relative paths), `data:` addresses and `#id` references; any other
> address, such as `https:`, is dropped.

## 8. Swatches for the theme picker

The theme picker shows four color swatches per theme. Without help, Questkeep computes them from
your CSS. To choose them yourself, add `preview` to the theme entry: background, surface, text
and accent, per mode:

```json
"preview": {
  "light": ["#f6efe3", "#fbf6ec", "#10282d", "#086863"],
  "dark": ["#071a1f", "#0b242a", "#e2f4f3", "#3fd0c4"]
}
```

## The finished plugin

```
lagoon-theme/
├─ plugin.json
├─ theme.css
└─ assets/
   └─ waves.svg
```

<details>
<summary><b>plugin.json</b></summary>

```json
{
  "id": "lagoon-theme",
  "name": "Lagoon Theme",
  "version": "0.1.0",
  "description": "Deep teal water by night, warm sand by day.",
  "author": "Your name",
  "apiVersion": 1,
  "themes": [
    {
      "id": "lagoon-theme",
      "name": "Lagoon",
      "description": "Deep teal water by night, warm sand by day.",
      "css": "theme.css",
      "params": [
        {
          "key": "accent",
          "label": "Accent color",
          "type": "color",
          "default": { "light": "#086863", "dark": "#3fd0c4" }
        },
        {
          "key": "roundness",
          "label": "Roundness",
          "hint": "How round corners of buttons, covers and dialogs are.",
          "type": "number",
          "default": 1.5,
          "min": 0,
          "max": 3,
          "step": 0.25
        },
        {
          "key": "titlebar",
          "label": "Title bar",
          "type": "select",
          "default": "waves",
          "advanced": true,
          "options": [
            { "value": "plain", "label": "Plain" },
            { "value": "waves", "label": "Waves" }
          ]
        }
      ],
      "preview": {
        "light": ["#f6efe3", "#fbf6ec", "#10282d", "#086863"],
        "dark": ["#071a1f", "#0b242a", "#e2f4f3", "#3fd0c4"]
      }
    }
  ]
}
```

</details>

<details>
<summary><b>theme.css</b></summary>

```css
/* Lagoon: dark mode */
:root[data-theme="lagoon-theme"][data-scheme="dark"] {
  --qk-color-bg: #071a1f;
  --qk-color-surface: #0b242a;
  --qk-color-surface-raised: #102f37;
  --qk-color-surface-hover: #163b44;
  --qk-color-surface-active: #1f4c57;
  --qk-color-border: #1c4049;
  --qk-color-text: #e2f4f3;
  --qk-color-text-muted: #9cc3c2;
  --qk-color-text-faint: #82b0af;
  --qk-color-cover-bg: #051216;
  --qk-color-scrollbar: #1f4c57;
}

/* Lagoon: light mode */
:root[data-theme="lagoon-theme"][data-scheme="light"] {
  --qk-color-bg: #f6efe3;
  --qk-color-surface: #fbf6ec;
  --qk-color-surface-raised: #ffffff;
  --qk-color-surface-hover: #eee3cf;
  --qk-color-surface-active: #e2d3b8;
  --qk-color-border: #dccdb2;
  --qk-color-text: #10282d;
  --qk-color-text-muted: #3f5a5e;
  --qk-color-text-faint: #526a6d;
  --qk-color-cover-bg: #e9dec9;
  --qk-color-scrollbar: #cdbd9f;
}

/* Both modes: values that are not colors */
:root[data-theme="lagoon-theme"] {
  --qk-radius-scale: var(--qk-param-roundness, 1.5);
}

/* The "Title bar" option: a wave pattern from the plugin's own file */
:root[data-theme="lagoon-theme"][data-param-titlebar="waves"] .titlebar {
  background-image: url("assets/waves.svg");
  background-repeat: repeat-x;
  background-position: left bottom;
}
```

</details>

## Share it

Zip the folder (with `plugin.json` at the top of the zip, or in a single folder inside it) and
share the `.zip`: others install it with **Install from file…**. See
[Publishing plugins](./Publishing-Plugins.md).

## Where to go next

- [Theme reference](./Theme-Reference.md): every group of variables, parameters in detail, how the
  default theme derives shades, problems and how they are reported.
- The theme editor is a good companion even for hand-written themes: **Customize…** on your theme
  shows every variable with the value your theme gives it, and what a derived color comes out as.
- [Your first extension](./Tutorial-Extension-Plugin.md): add buttons and pages with JavaScript.
