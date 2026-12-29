import { createEffect, createSignal, For, onSettled, Show } from "solid-js";
import type { ListField } from "../../bindings/ListField";
import { translator } from "../../i18n";
import { gamePage } from "../../i18n/gamePage";
import { chipsThatFit } from "../../lib/gamePage";
import { FilterChip } from "../GameSections";
import { ariaBool } from "../../lib/ariaBool";

const tr = translator(gamePage);

/** Rows of chips a chip group shows until it is expanded. */
const CHIP_ROWS = 2;

/**
 * A labeled group of filter chips: as many as fit in two rows, then a "+N" toggle that shows
 * them all. A hidden copy of every chip gives their widths at the current layout.
 */
export function ChipGroup(props: {
  label: string;
  field: ListField;
  values: string[];
  plain?: boolean;
}) {
  const [all, setAll] = createSignal(false);
  const [fit, setFit] = createSignal(Number.POSITIVE_INFINITY);
  let list: HTMLUListElement | undefined;
  let measure: HTMLDivElement | undefined;

  function refit() {
    if (!list || !measure) return;
    const widths = [...measure.querySelectorAll<HTMLElement>("[data-chip]")].map(
      (chip) => chip.offsetWidth,
    );
    const more = measure.querySelector<HTMLElement>("[data-more]")?.offsetWidth ?? 0;
    const gap = Number.parseFloat(getComputedStyle(list).columnGap) || 0;
    setFit(chipsThatFit(widths, list.clientWidth, more, gap, CHIP_ROWS));
  }

  onSettled(() => {
    refit();
    // The list's width, and the copy's: other values or language change what fits.
    const observer = new ResizeObserver(() => refit());
    if (list) observer.observe(list);
    if (measure) observer.observe(measure);
    return () => observer.disconnect();
  });
  createEffect(() => props.values, refit, { defer: true });

  const shown = () => (all() ? props.values : props.values.slice(0, fit()));
  const rest = () => props.values.length - shown().length;
  return (
    <Show when={props.values.length > 0}>
      <div class="chip-group">
        <h4 class="details-card__subtitle">{props.label}</h4>
        <div ref={(el) => (measure = el)} class="chips chips--measure" aria-hidden="true">
          <For each={props.values}>
            {(value) => (
              <span data-chip>
                <FilterChip field={props.field} value={value} plain={props.plain} />
              </span>
            )}
          </For>
          <span data-more class="chip chip--plain chip--link">
            +{props.values.length}
          </span>
        </div>
        <ul ref={(el) => (list = el)} class="chips" aria-label={props.label}>
          <For each={shown()}>
            {(value) => (
              <li>
                <FilterChip field={props.field} value={value} plain={props.plain} />
              </li>
            )}
          </For>
          <Show when={rest() > 0 || all()}>
            <li>
              <button
                type="button"
                class="chip chip--plain chip--link"
                aria-expanded={ariaBool(all())}
                onClick={() => setAll((open) => !open)}
              >
                {all() ? tr("fewer") : `+${rest()}`}
              </button>
            </li>
          </Show>
        </ul>
      </div>
    </Show>
  );
}
