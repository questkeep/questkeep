import { For, Show } from "solid-js";
import { translator } from "../../i18n";
import { gameEdit } from "../../i18n/gameEdit";
import type { GameKind } from "../../bindings/GameKind";
import { store } from "../../lib/store";
import { ChipInput } from "../ChipInput";
import { fieldId, type MetadataDraft } from "./draft";
import { fieldLabel } from "./FieldLabel";
import { ariaBool } from "../../lib/ariaBool";

const tr = translator(gameEdit);

const KINDS: readonly (readonly [GameKind, "kindGame" | "kindApp"])[] = [
  ["game", "kindGame"],
  ["app", "kindApp"],
];

/** General: name, release date, type, description, and the user's own score, time and notes. */
export function GeneralSection(props: {
  draft: MetadataDraft;
  name: string;
  onName: (value: string) => void;
  sortingName: string | null;
  onSortingName: (value: string | null) => void;
  metadataName: string | null;
  onMetadataName: (value: string | null) => void;
  kind: GameKind;
  onKind: (kind: GameKind) => void;
  completion: string | null;
  onCompletion: (status: string | null) => void;
  score: number | null;
  onScore: (score: number | null) => void;
  playHours: string;
  onPlayHours: (value: string) => void;
  playMinutes: string;
  onPlayMinutes: (value: string) => void;
  /** Whether the typed time is valid. */
  playtimeValid: boolean;
  categoryNames: string[];
  onCategoryNames: (names: string[]) => void;
  notes: string;
  onNotes: (value: string) => void;
}) {
  const draft = () => props.draft;
  const label = (text: string, field: Parameters<typeof fieldId>[0]) =>
    fieldLabel(draft(), text, field);
  return (
    <div class="edit-section">
      <div class="edit-grid">
        <label class="field field--full">
          <span class="field__label">{tr("name")}</span>
          <input
            class="input"
            data-autofocus
            value={props.name}
            onInput={(event) => props.onName(event.currentTarget.value)}
          />
        </label>
        <label class="field">
          <span class="field__label edit-field__label">
            {tr("sortingName")}
            <span class="edit-field__source">
              {props.sortingName ? tr("yourOwn") : tr("automatic")}
            </span>
          </span>
          <input
            class="input"
            value={props.sortingName ?? ""}
            placeholder={draft().info()?.automaticSortingName}
            onInput={(event) => props.onSortingName(event.currentTarget.value || null)}
          />
        </label>
        <label class="field">
          <span class="field__label edit-field__label">
            {tr("metadataName")}
            <span class="edit-field__source">
              {props.metadataName ? tr("yourOwn") : tr("automatic")}
            </span>
          </span>
          <input
            class="input"
            value={props.metadataName ?? ""}
            placeholder={draft().info()?.automaticMetadataName}
            onInput={(event) => props.onMetadataName(event.currentTarget.value || null)}
          />
          <span class="field__hint">{tr("metadataNameHint")}</span>
        </label>
        <div class="field">
          {label(tr("releaseDate"), "releaseDate")}
          <input
            id={fieldId("releaseDate")}
            class={["input", { "input--edited": draft().isEdited("releaseDate") }]}
            value={draft().values()?.releaseDate ?? ""}
            placeholder="YYYY-MM-DD"
            onInput={(event) => draft().setField("releaseDate", event.currentTarget.value)}
          />
        </div>
        <div class="field">
          <span class="field__label" id="edit-kind">
            {tr("type")}
          </span>
          <div class="segmented" role="radiogroup" aria-labelledby="edit-kind">
            <For each={KINDS}>
              {([value, text]) => (
                <button
                  type="button"
                  role="radio"
                  class="segmented__option"
                  aria-checked={ariaBool(props.kind === value)}
                  onClick={() => props.onKind(value)}
                >
                  {tr(text)}
                </button>
              )}
            </For>
          </div>
        </div>
        <div class="field field--full">
          {label(tr("description"), "description")}
          <textarea
            id={fieldId("description")}
            class={["input input--multiline", { "input--edited": draft().isEdited("description") }]}
            rows={6}
            value={draft().values()?.description ?? ""}
            onInput={(event) => draft().setField("description", event.currentTarget.value || null)}
          />
        </div>
      </div>
      <h3 class="edit-section__title">{tr("you")}</h3>
      <div class="edit-grid">
        <Show when={props.kind === "game"}>
          <div class="field field--full">
            <span class="field__label" id="edit-completion">
              {tr("completionStatus")}
            </span>
            <div class="segmented" role="radiogroup" aria-labelledby="edit-completion">
              <For each={store.completion().statuses}>
                {(status) => (
                  <button
                    type="button"
                    role="radio"
                    class="segmented__option"
                    aria-checked={ariaBool(props.completion === status.id)}
                    onClick={() =>
                      props.onCompletion(props.completion === status.id ? null : status.id)
                    }
                  >
                    {status.name}
                  </button>
                )}
              </For>
            </div>
          </div>
        </Show>
        <div class="field">
          <span class="field__label edit-field__label" id="edit-score">
            {tr("yourScore")}
            <span class="edit-field__source">
              {props.score === null ? tr("noScore") : tr("scoreValue", { score: props.score ?? 0 })}
            </span>
          </span>
          <div class="edit-score">
            <input
              type="range"
              min="0"
              max="100"
              step="1"
              aria-labelledby="edit-score"
              value={props.score ?? 50}
              class={{ "edit-score--empty": props.score === null }}
              onInput={(event) => props.onScore(Number(event.currentTarget.value))}
            />
            <button
              type="button"
              class="btn btn--sm btn--ghost"
              disabled={props.score === null}
              onClick={() => props.onScore(null)}
            >
              {tr("clear")}
            </button>
          </div>
        </div>
        <div class="field">
          <span class="field__label" id="edit-playtime">
            {tr("playtime")}
          </span>
          <div class="edit-playtime" role="group" aria-labelledby="edit-playtime">
            <label class="edit-playtime__part">
              <input
                class="input"
                type="number"
                min="0"
                step="1"
                inputmode="numeric"
                aria-label={tr("hours")}
                aria-invalid={props.playtimeValid ? undefined : "true"}
                value={props.playHours}
                onInput={(event) => props.onPlayHours(event.currentTarget.value)}
              />
              <span class="muted">{tr("hours")}</span>
            </label>
            <label class="edit-playtime__part">
              <input
                class="input"
                type="number"
                min="0"
                max="59"
                step="1"
                inputmode="numeric"
                aria-label={tr("minutes")}
                aria-invalid={props.playtimeValid ? undefined : "true"}
                value={props.playMinutes}
                onInput={(event) => props.onPlayMinutes(event.currentTarget.value)}
              />
              <span class="muted">{tr("minutes")}</span>
            </label>
          </div>
          <span class="field__hint">{tr("playtimeHint")}</span>
        </div>
        <div class="field">
          <span class="field__label">{tr("categories")}</span>
          <ChipInput
            label={tr("categories")}
            values={props.categoryNames}
            suggestions={store.categories().map((c) => c.name)}
            onChange={props.onCategoryNames}
          />
        </div>
        <label class="field field--full">
          <span class="field__label">{tr("notes")}</span>
          <textarea
            class="input input--multiline"
            rows={3}
            placeholder={tr("notesPlaceholder")}
            value={props.notes}
            onInput={(event) => props.onNotes(event.currentTarget.value)}
          />
        </label>
      </div>
    </div>
  );
}
