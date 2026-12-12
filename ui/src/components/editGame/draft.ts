import type { GameEditInfo } from "../../bindings/GameEditInfo";
import type { GameMetadata } from "../../bindings/GameMetadata";
import type { MetadataField } from "../../bindings/MetadataField";

/** The metadata fields of the Edit game draft, as the General and Details sections read them. */
export type MetadataDraft = {
  info: () => GameEditInfo | undefined;
  values: () => GameMetadata | null;
  isEdited: (field: MetadataField) => boolean;
  setField: <K extends MetadataField>(field: K, value: GameMetadata[K]) => void;
  resetField: (field: MetadataField) => void;
  /** Number fields as typed, by key. */
  numbers: () => Record<string, string>;
  /** A number field was typed in: keeps the text and marks `field` as edited. */
  typeNumber: (key: string, text: string, field: MetadataField) => void;
};

/** The id of a metadata field's input, for its label. */
export const fieldId = (field: MetadataField) => `edit-field-${field}`;
