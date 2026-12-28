import { createEffect, createMemo, createSignal, onSettled, Show } from "solid-js";
import { createResource } from "../../lib/resource";
import type { Game } from "../../bindings/Game";
import { cssColorLuminance, haloOn, logoLegibility } from "../../lib/logoContrast";
import { logoFrame as measureLogo } from "../../lib/logoFrame";
import { store } from "../../lib/store";

/**
 * The game's title: its logo when it has one that shows, else the name as text. A logo that
 * hardly shows on the page gets a halo, or the title as text if nearly invisible.
 */
export function GameLogo(props: {
  game: Game;
  /** The panel's root element, whose surface color the hero fades into. */
  root: () => HTMLElement | undefined;
}) {
  const [logoFailed, setLogoFailed] = createSignal(false);
  const gameId = createMemo(() => props.game.id);
  createEffect(
    gameId,
    () => {
      setLogoFailed(false);
    },
    { defer: true },
  );

  // The logo stands in for the title text; one that does not load leaves the text.
  const logoUrl = () => (logoFailed() ? null : store.logoUrl(props.game));
  /** Where the logo's solid artwork sits; it is sized by that and its glow spills around. */
  const [logoFrame] = createResource(logoUrl, measureLogo);
  /** Changes when the theme or scheme does (attributes on <html>), and once the panel is in place. */
  const [themeChange, setThemeChange] = createSignal(0);
  onSettled(() => {
    setThemeChange((n) => n + 1);
    const observer = new MutationObserver(() => setThemeChange((n) => n + 1));
    observer.observe(document.documentElement, { attributes: true });
    return () => observer.disconnect();
  });
  /**
   * A logo that hardly shows on the page gets a halo, or the title as text if nearly invisible.
   * Judged against the color the hero fades into, read again when the theme changes.
   */
  const logoLook = createMemo(() => {
    themeChange();
    const measured = logoFrame.ready ? logoFrame() : null;
    const surface = measured
      ? getComputedStyle(props.root() ?? document.documentElement).getPropertyValue(
          "--qk-color-surface",
        )
      : "";
    const background = measured ? cssColorLuminance(surface) : null;
    if (!measured || background === null)
      return { legibility: "ok" as const, haloOn: "dark" as const };
    return {
      legibility: logoLegibility(measured.brightness, background),
      haloOn: haloOn(background),
    };
  });

  return (
    <Show
      when={logoLook().legibility === "text" ? null : logoUrl()}
      fallback={<h2 class="details__title">{props.game.name}</h2>}
    >
      {(src) => {
        // Width / height of the loaded image, for logos without a frame (WebP).
        const [natural, setNatural] = createSignal<number>();
        const frame = () => (logoFrame.ready ? logoFrame() : null);
        const aspect = () => frame()?.aspect ?? natural();
        return (
          <h2 class="details__title details__title--logo">
            <span class="visually-hidden">{props.game.name}</span>
            <span
              class={[
                "details__logo",
                {
                  "details__logo--ready": logoFrame.ready,
                  "details__logo--halo-dark":
                    logoLook().legibility === "halo" && logoLook().haloOn === "dark",
                  "details__logo--halo-light":
                    logoLook().legibility === "halo" && logoLook().haloOn === "light",
                },
              ]}
              style={{
                "--qk-logo-aspect": aspect()?.toFixed(4),
                "--qk-logo-left": frame()?.left.toFixed(4),
                "--qk-logo-top": frame()?.top.toFixed(4),
                "--qk-logo-width": frame()?.width.toFixed(4),
                "--qk-logo-height": frame()?.height.toFixed(4),
              }}
            >
              <img
                src={src()}
                alt=""
                draggable="false"
                onLoad={(event) => {
                  const { naturalWidth: w, naturalHeight: h } = event.currentTarget;
                  setNatural(w > 0 && h > 0 ? w / h : undefined);
                }}
                onError={() => setLogoFailed(true)}
              />
            </span>
          </h2>
        );
      }}
    </Show>
  );
}
