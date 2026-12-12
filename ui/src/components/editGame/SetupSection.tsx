import { translator } from "../../i18n";
import { gameEdit } from "../../i18n/gameEdit";
import { gameSetup } from "../../i18n/gameSetup";
import { shellAddGame } from "../../i18n/shellAddGame";
import type { MetadataLink } from "../../bindings/MetadataLink";
import type { PlayAction } from "../../bindings/PlayAction";
import { deriveGameName } from "../../lib/names";
import { pickDirectory, pickExecutable } from "../../lib/pickers";
import { MetadataLinkPicker } from "../MetadataLinkPicker";

const tr = translator(gameEdit);
const trSetup = translator(gameSetup);
const trAdd = translator(shellAddGame);

/** Setup (games added by hand): the executable, name, arguments and the details' source. */
export function SetupSection(props: {
  isNew: boolean;
  /** The launch being edited. */
  action: PlayAction;
  onChange: (change: Partial<PlayAction>) => void;
  name: string;
  /** The user typed a name. */
  onNameInput: (value: string) => void;
  /** Add game: a name found from the executable or the metadata (kept if the user typed one). */
  onProposeName: (value: string) => void;
  onShowPrograms: () => void;
  link: MetadataLink | null;
  linkPending: boolean;
  onLinkChange: (link: MetadataLink | null) => void;
}) {
  async function chooseExecutable() {
    const path = await pickExecutable();
    if (path === null) return;
    props.onChange({ target: path });
    props.onProposeName(deriveGameName(path));
  }
  async function chooseWorkingDir() {
    const path = await pickDirectory();
    if (path !== null) props.onChange({ workingDir: path });
  }
  return (
    <div class="edit-section">
      <button type="button" class="btn add-game__programs" onClick={() => props.onShowPrograms()}>
        {trSetup("installedPrograms")}
      </button>
      <div class="field">
        <span class="field__label">{trAdd("executable")}</span>
        <span class="field__row">
          <input
            class="input"
            aria-label={trAdd("executablePath")}
            placeholder={trAdd("noFile")}
            value={props.action.target}
            onInput={(event) => props.onChange({ target: event.currentTarget.value })}
          />
          <button
            type="button"
            class="btn"
            data-autofocus={props.isNew ? true : undefined}
            onClick={() => void chooseExecutable()}
          >
            {trAdd("chooseExecutable")}
          </button>
        </span>
      </div>
      <div class="edit-grid">
        <label class="field field--full">
          <span class="field__label">{tr("name")}</span>
          <input
            class="input"
            value={props.name}
            onInput={(event) => props.onNameInput(event.currentTarget.value)}
          />
        </label>
        <label class="field">
          <span class="field__label">{trAdd("arguments")}</span>
          <input
            class="input"
            value={props.action.args ?? ""}
            onInput={(event) => props.onChange({ args: event.currentTarget.value.trim() || null })}
          />
        </label>
        <label class="field">
          <span class="field__label">{trAdd("workingDir")}</span>
          <span class="field__row">
            <input
              class="input"
              value={props.action.workingDir ?? ""}
              onInput={(event) =>
                props.onChange({ workingDir: event.currentTarget.value.trim() || null })
              }
            />
            <button type="button" class="btn" onClick={() => void chooseWorkingDir()}>
              {trAdd("browse")}
            </button>
          </span>
        </label>
      </div>
      <h3 class="edit-section__title">{trSetup("metadataTitle")}</h3>
      <p class="field__hint">{trSetup("metadataHint")}</p>
      <MetadataLinkPicker
        query={props.name}
        link={props.link}
        pending={props.linkPending}
        onChange={(next) => {
          props.onLinkChange(next);
          if (next !== null) props.onProposeName(next.name);
        }}
      />
    </div>
  );
}
