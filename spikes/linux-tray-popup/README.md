# Linux tray popup test

A throwaway program that answers whether Questkeep's custom tray popup can open next to the tray
icon on Linux. It is not part of the workspace or the app.

It puts a tray icon on D-Bus (StatusNotifierItem) **without a native menu**. Then it logs what the
panel does with it: which properties it reads, and whether a right click calls `ContextMenu(x, y)`
and with which coordinates. On that call it opens a stand-in popup (a 3×2 grid of colored tiles)
next to the click, through one of two backends:

- **layer**: a wlr-layer-shell surface pinned to the monitor's top-left corner, with margins
  worked out from the click. Works on KDE Plasma, Sway, Hyprland, COSMIC and niri. Not GNOME.
- **x11**: an X11 window at absolute coordinates. Works in X11 sessions, and through XWayland in
  Wayland sessions. This is the route for GNOME.

Keys inside the popup: arrows or Tab move the selection, Enter picks a tile, Esc closes. A click on
a tile picks it. Losing focus, a click outside it (x11 override mode only) or another tray click
also closes it. Each close is logged with its reason.

## Testing in Hyper-V VMs

`vm/` has the helpers used for the results below (run from Windows, user in the Hyper-V
Administrators group): `vm-shot.ps1` (VM screen to PNG), `vm-mouse.ps1` (move, click),
`vm-key.ps1` (keys), `spike-run.ps1` (start the program in the VM's desktop session over SSH;
the VM needs automatic login).

## Build and run

Pure Rust: no `-dev` packages are needed.

```sh
curl --proto '=https' -sSf https://sh.rustup.rs | sh   # if cargo is missing
cd spikes/linux-tray-popup
cargo run --release 2>&1 | tee "log-$(date +%H%M%S).txt"
```

**GNOME** only shows tray icons with the AppIndicator extension. Ubuntu ships it. Elsewhere,
install `gnome-shell-extension-appindicator`, log out and back in, and run
`gnome-extensions enable appindicatorsupport@rgcjonas.gmail.com`.

## Settings (environment variables)

| Variable | Values | Default |
|---|---|---|
| `SPIKE_BACKEND` | `auto`, `layer`, `x11` | `auto`: layer if the compositor has it, else x11 |
| `SPIKE_OPEN_ON` | `context` (right click), `activate` (left click), `any` | `context` |
| `SPIKE_KEYBOARD` | `on-demand`, `exclusive` (layer only) | `on-demand` |
| `SPIKE_X11` | `managed`, `override` (override-redirect + grabs) | `managed` |
| `SPIKE_X11_TYPE` | `_NET_WM_WINDOW_TYPE_` suffix: `utility`, `dialog`, `popup_menu`, `dropdown_menu`, `normal`, ... | `utility` |
| `SPIKE_X11_SCALE` | factor applied to the click coordinates before placing the X11 window | `1` |

## What to run

On each desktop, run the default first, then the variants. Each time, right click the icon a few
times: near the panel's end, on a second monitor if you have one, and with scaling at 100 % and at
a fractional value such as 125 % or 150 %.

**KDE Plasma (Wayland)**

1. default (layer, on-demand keyboard)
2. `SPIKE_KEYBOARD=exclusive`
3. `SPIKE_BACKEND=x11`, then also with `SPIKE_X11=override`

**GNOME (Wayland, AppIndicator extension on)**

1. default (this picks x11 through XWayland)
2. `SPIKE_X11=override`
3. `SPIKE_X11_TYPE=dialog` and `SPIKE_X11_TYPE=popup_menu`
4. `SPIKE_OPEN_ON=any`, if a right click logs nothing

**Any X11 session** (Plasma X11, Cinnamon, XFCE, MATE): the default.

## What to report

Send the log files, plus one line per run on what you saw:

- **Icon:** does it show? Is it sharp?
- **Right click:** does `ContextMenu(x, y)` appear in the log? Do the coordinates match the
  click, or the icon? Compare them with the outputs (`wayland: output ...`) and monitors
  (`x11: monitor ...`) listed at start.
- **Placement:** where did the popup appear? Next to the icon, offset, on the wrong monitor? For
  x11, does the log say `exact` or `MOVED`?
- **Focus:** do the arrow keys work straight away, or only after clicking into the popup?
- **Closing:** does a click elsewhere close it (`keyboard focus lost` / `click outside`)?
- **Looks:** any border or shadow from the window manager, a taskbar entry, an animation, or
  blurry tiles at fractional scaling?

## Results (2026-12-17, Hyper-V VMs, one 1920×1080 monitor, scale 100 %)

Tested in two Hyper-V VMs: Fedora 45 KDE Plasma (Wayland) and Ubuntu 26.04.1 GNOME 50.1 (Wayland,
`ubuntu-appindicators` extension). The program was driven from Windows with the helpers in `vm/`:
screenshots through Hyper-V, mouse and keyboard input through Hyper-V, and the program started in
the logged-in session over SSH.

**What the panels send**

| | Right click | Single left click | Double left click | Middle click |
|---|---|---|---|---|
| KDE Plasma (`kded6`) | `ContextMenu(x, y)` | `Activate(x, y)` | — | — |
| GNOME + AppIndicator extension | nothing (it toggles its own native menu, which is empty) | nothing | `Activate(x, y)` | `SecondaryActivate(x, y)` |

- Both send the **exact click position in global logical coordinates**, and both call
  `ProvideXdgActivationToken` before each call.
- **GNOME's extension drops an item without a `Menu` property** (`UnknownProperty`, the icon never
  shows). `Menu = /NO_DBUSMENU` is accepted by both GNOME and Plasma, and Plasma still calls
  `ContextMenu` with it. This means `ksni` is out: it always serves a native menu and rejects
  `ContextMenu`.
- **On GNOME a right click can never reach the app.** The extension handles the right button
  itself (`indicatorStatusIcon.js`, `vfunc_button_press_event`), so the popup can only open on a
  double left click or a middle click there, unless we ship a native menu.

**Popup placement and behaviour**

| | Placement | Keyboard | Click outside | Click icon again |
|---|---|---|---|---|
| KDE, layer-shell (default) | exact, first frame after 1 ms, but it covers the panel's top 16 px | focus at once (on-demand and exclusive behave the same) | closes (focus lost) | closes (toggle) |
| KDE, X11 managed (XWayland) | 7 px higher than asked: KWin keeps it off the panel | focus at once | closes | — |
| KDE, X11 override-redirect | exact | grabs work | **does not close** (an X11 grab doesn't see Wayland windows); Esc does | — |
| GNOME, X11 managed (XWayland) | 9 px lower than asked: Mutter keeps it below the top bar | focus at once | closes | closes (toggle) |
| GNOME, X11 override-redirect | exact, covers the top bar's edge | **grabs report success but no key arrives** | **does not close** | — |

No window frame, shadow, dock or taskbar entry showed in any mode. Screenshots are in `results/`.

**Conclusions**

1. **KDE: layer-shell.** It works now. Anchor the popup to the panel's screen edge with margin
   `GAP` and `exclusive_zone = 0` instead of computing an absolute top margin. The compositor then
   keeps it clear of the panel, which fixes the 16 px overlap.
2. **GNOME: a managed X11 window through XWayland** (`_NET_WM_WINDOW_TYPE_UTILITY`, above, skip
   taskbar, no decorations, `USPosition`). It is placed right, gets focus and closes on outside
   clicks. Never override-redirect: it locks up the popup.
3. **Which click opens it:** KDE: right click. GNOME: double click or middle click; left single
   and right click are taken by the extension. Opening on any of `ContextMenu`, `Activate` and
   `SecondaryActivate` covers both, with the left click on KDE still showing the main window.
4. The X11 pointer position is useless under Wayland (always the last X11 position, here
   `960, 540`): placement must use the coordinates from the panel's call.

**Not covered yet:** two monitors (Hyper-V's console has one), fractional scaling (125 %, 150 %),
plain GNOME without the extension (no tray at all), wlroots compositors and COSMIC, and Plasma
or GNOME on X11.
