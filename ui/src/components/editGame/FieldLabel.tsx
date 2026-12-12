import { Show } from "solid-js";
import { translator } from "../../i18n";
import { gameEdit } from "../../i18n/gameEdit";
import type { GameEditInfo } from "../../bindings/GameEditInfo";
import type { MetadataField } from "../../bindings/MetadataField";
import { sourceLabel, sourceName } from "../../lib/editGame";
import { sourceName as storeName } from "../SourceIcon";
import { fieldId, type MetadataDraft } from "./draft";

const tr = translator(gameEdit);

const nameOf = (id: string) => storeName(id);

/** The label row of a metadata field: its name and where the value comes from. */
export function FieldLabel(props: {
  label: string;
  field: MetadataField;
  info: GameEditInfo;
  edited: boolean;
  onReset: () => void;
}) {
  const source = () => props.info.automaticSources[props.field];
  // The source note sits next to the <label>, not inside it: it can hold a button.
  return (
    <span class="field__label edit-field__label">
      <label for={fieldId(props.field)}>{props.label}</label>
      <Show
        when={props.edited}
        fallback={<span class="edit-field__source">{sourceLabel(source(), nameOf)}</span>}
      >
        <span class="edit-field__source edit-field__source--user">
          {tr("editedByYou")} ·{" "}
          <button type="button" class="link-btn" onClick={() => props.onReset()}>
            {source() === undefined
              ? tr("clear")
              : tr("useValue", { source: sourceName(source(), nameOf) })}
          </button>
        </span>
      </Show>
    </span>
  );
}

/** A metadata field's [`FieldLabel`], wired to the draft. */
export const fieldLabel = (draft: MetadataDraft, text: string, field: MetadataField) => (
  <FieldLabel
    label={text}
    field={field}
    info={draft.info() as GameEditInfo}
    edited={draft.isEdited(field)}
    onReset={() => draft.resetField(field)}
  />
);
