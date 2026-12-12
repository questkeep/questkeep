import { translator } from "../../i18n";
import { gameEdit } from "../../i18n/gameEdit";
import type { Game } from "../../bindings/Game";
import type { ImageSlot } from "../../bindings/ImageSlot";
import type { ImageDrafts } from "../../lib/editDrafts";
import { ImageRow } from "./ImageRow";

const tr = translator(gameEdit);

/** Images: cover, background, logo and icon, each a draft until Save. */
export function ImagesSection(props: {
  game: Game;
  drafts: ImageDrafts;
  /** Whether the image is (or will be on Save) one the user chose. */
  userImage: (slot: ImageSlot) => boolean;
  onChoose: (slot: ImageSlot) => void;
  onPick: (slot: ImageSlot) => void;
  onRemove: (slot: ImageSlot) => void;
}) {
  return (
    <div class="edit-section">
      <ImageRow
        game={props.game}
        slot="cover"
        title={tr("imgCover")}
        hint={tr("imgCoverHint")}
        path={props.game.coverPath}
        draft={props.drafts.get("cover")}
        user={props.userImage("cover")}
        onChoose={() => props.onChoose("cover")}
        onPick={() => props.onPick("cover")}
        onRemove={() => props.onRemove("cover")}
      />
      <ImageRow
        game={props.game}
        slot="background"
        title={tr("imgBackground")}
        hint={tr("imgBackgroundHint")}
        path={props.game.backgroundPath}
        draft={props.drafts.get("background")}
        user={props.userImage("background")}
        onChoose={() => props.onChoose("background")}
        onPick={() => props.onPick("background")}
        onRemove={() => props.onRemove("background")}
      />
      <ImageRow
        game={props.game}
        slot="logo"
        title={tr("imgLogo")}
        hint={tr("imgLogoHint")}
        path={props.game.logoPath}
        draft={props.drafts.get("logo")}
        user={props.userImage("logo")}
        onChoose={() => props.onChoose("logo")}
        onPick={() => props.onPick("logo")}
        onRemove={() => props.onRemove("logo")}
      />
      <ImageRow
        game={props.game}
        slot="icon"
        title={tr("imgIcon")}
        hint={tr("imgIconHint")}
        path={props.game.iconPath}
        draft={props.drafts.get("icon")}
        user={props.userImage("icon") && (props.drafts.has("icon") || props.game.iconPath !== null)}
        onChoose={() => props.onChoose("icon")}
        onPick={() => props.onPick("icon")}
        onRemove={() => props.onRemove("icon")}
      />
      <p class="field__hint">{tr("imagesHint")}</p>
    </div>
  );
}
