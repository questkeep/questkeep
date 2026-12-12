import type { GameCopy } from "../../bindings/GameCopy";
import { copyLabel } from "../../lib/copies";
import { sourceName } from "../SourceIcon";

/** A copy's store, and what tells it apart from another copy of the same store. */
export const label = (copy: GameCopy) => copyLabel(copy, sourceName);
