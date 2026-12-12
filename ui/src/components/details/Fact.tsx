import { Show } from "solid-js";
import type { ListField } from "../../bindings/ListField";
import { translator } from "../../i18n";
import { gamePage } from "../../i18n/gamePage";
import { FilterValues } from "../GameSections";

const tr = translator(gamePage);

/** A Details row whose values open Explore; hidden without values. */
type FactKey = Parameters<typeof tr>[0];
export function Fact(props: {
  label: FactKey;
  plural?: FactKey;
  field: ListField;
  values: string[];
}) {
  return (
    <Show when={props.values.length > 0}>
      <dt>{props.values.length > 1 && props.plural ? tr(props.plural) : tr(props.label)}</dt>
      <dd>
        <FilterValues field={props.field} values={props.values} />
      </dd>
    </Show>
  );
}
