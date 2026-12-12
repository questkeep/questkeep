import { For, type JSX } from "solid-js";
import { translator } from "../../i18n";
import { gameEdit } from "../../i18n/gameEdit";
import { shellAddGame } from "../../i18n/shellAddGame";
import type { MetadataField } from "../../bindings/MetadataField";
import { LIST_FIELDS } from "../../lib/editGame";
import { pickManualFile } from "../../lib/pickers";
import { store } from "../../lib/store";
import { ChipInput } from "../ChipInput";
import { fieldId, type MetadataDraft } from "./draft";
import { fieldLabel } from "./FieldLabel";

const tr = translator(gameEdit);
const trAdd = translator(shellAddGame);

/** Details: genres, companies, version, manual and the number fields. */
export function DetailsSection(props: { draft: MetadataDraft }) {
  const draft = () => props.draft;
  const isEdited = (field: MetadataField) => draft().isEdited(field);
  const label = (text: string, field: MetadataField) => fieldLabel(draft(), text, field);
  const numberInput = (
    key: string,
    labelText: JSX.Element,
    field: MetadataField,
    hint?: string,
  ) => (
    <div class="field">
      {labelText}
      <input
        id={fieldId(field)}
        class="input"
        classList={{ "input--edited": isEdited(field) }}
        inputmode="decimal"
        value={draft().numbers()[key] ?? ""}
        placeholder={hint}
        onInput={(event) => draft().typeNumber(key, event.currentTarget.value, field)}
      />
    </div>
  );
  return (
    <div class="edit-section">
      <p class="field__hint">{tr("detailsHint")}</p>
      <div class="edit-grid">
        <For each={LIST_FIELDS}>
          {(entry) => (
            <div class="field" classList={{ "field--full": entry.wide === true }}>
              {label(tr(entry.label), entry.field)}
              <ChipInput
                label={tr(entry.label)}
                id={fieldId(entry.field)}
                values={draft().values()?.[entry.field] ?? []}
                edited={isEdited(entry.field)}
                suggestions={(store.valueLists()[entry.values] ?? []).map((v) => v.name)}
                onChange={(list) => draft().setField(entry.field, list)}
              />
            </div>
          )}
        </For>
        <div class="field">
          {label(tr("fieldVersion"), "version")}
          <input
            id={fieldId("version")}
            class="input"
            classList={{ "input--edited": isEdited("version") }}
            value={draft().values()?.version ?? ""}
            placeholder="1.0.0"
            onInput={(event) => draft().setField("version", event.currentTarget.value || null)}
          />
        </div>
        <div class="field field--full">
          {label(tr("fieldManual"), "manual")}
          <span class="field__row">
            <input
              id={fieldId("manual")}
              class="input"
              classList={{ "input--edited": isEdited("manual") }}
              value={draft().values()?.manual ?? ""}
              placeholder={tr("manualPlaceholder")}
              onInput={(event) => draft().setField("manual", event.currentTarget.value || null)}
            />
            <button
              type="button"
              class="btn"
              onClick={() =>
                void pickManualFile().then(
                  (path) => path !== null && draft().setField("manual", path),
                )
              }
            >
              {trAdd("browse")}
            </button>
          </span>
        </div>
      </div>
      <h3 class="edit-section__title">{tr("numbers")}</h3>
      <div class="edit-grid">
        {numberInput(
          "criticScore",
          label(tr("criticScore"), "criticScore"),
          "criticScore",
          "0–100",
        )}
        {numberInput(
          "communityScore",
          label(tr("communityScore"), "communityScore"),
          "communityScore",
          "0–100",
        )}
        {numberInput("ttbMain", label(tr("ttbMain"), "timeToBeat"), "timeToBeat")}
        <div class="field">
          <span class="field__label">{tr("ttbOthers")}</span>
          <span class="field__row">
            <input
              class="input"
              classList={{ "input--edited": isEdited("timeToBeat") }}
              inputmode="decimal"
              aria-label={tr("ttbExtraAria")}
              value={draft().numbers().ttbExtra ?? ""}
              onInput={(event) =>
                draft().typeNumber("ttbExtra", event.currentTarget.value, "timeToBeat")
              }
            />
            <input
              class="input"
              classList={{ "input--edited": isEdited("timeToBeat") }}
              inputmode="decimal"
              aria-label={tr("ttbCompleteAria")}
              value={draft().numbers().ttbComplete ?? ""}
              onInput={(event) =>
                draft().typeNumber("ttbComplete", event.currentTarget.value, "timeToBeat")
              }
            />
          </span>
        </div>
        {numberInput("installSize", label(tr("installSize"), "installSize"), "installSize")}
      </div>
    </div>
  );
}
