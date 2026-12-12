import { translator } from "../../i18n";
import { gameSetup } from "../../i18n/gameSetup";
import type { MetadataLink } from "../../bindings/MetadataLink";
import { MetadataLinkPicker } from "../MetadataLinkPicker";

const trSetup = translator(gameSetup);

/** Metadata (games from a store): pick the IGDB game the details come from. */
export function MetadataSection(props: {
  name: string;
  link: MetadataLink | null;
  pending: boolean;
  onChange: (link: MetadataLink | null) => void;
}) {
  return (
    <div class="edit-section">
      <h3 class="edit-section__title">{trSetup("metadataTitle")}</h3>
      <p class="field__hint">{trSetup("metadataStoreHint")}</p>
      <MetadataLinkPicker
        igdbOnly
        query={props.name}
        link={props.link}
        pending={props.pending}
        onChange={props.onChange}
      />
    </div>
  );
}
