import { translator } from "../../i18n";
import { gameEdit } from "../../i18n/gameEdit";

const tr = translator(gameEdit);

/** Tracking: whether launches are recorded and which programs are ignored. */
export function TrackingSection(props: {
  detectLaunches: boolean;
  onDetectLaunches: (value: boolean) => void;
  /** One pattern per line. */
  ignored: string;
  onIgnored: (value: string) => void;
}) {
  return (
    <div class="edit-section">
      <label class="check">
        <input
          type="checkbox"
          checked={props.detectLaunches}
          onChange={(event) => props.onDetectLaunches(event.currentTarget.checked)}
        />
        <span>{tr("recordPlaytime")}</span>
      </label>
      <label class="field">
        <span class="field__label">{tr("ignoredPrograms")}</span>
        <textarea
          class="input input--multiline"
          rows={4}
          placeholder={"Launcher.exe\n*patcher*"}
          value={props.ignored}
          aria-describedby="ignored-programs-hint"
          onInput={(event) => props.onIgnored(event.currentTarget.value)}
        />
      </label>
      <p class="field__hint" id="ignored-programs-hint">
        {tr("ignoredHint")}
      </p>
    </div>
  );
}
