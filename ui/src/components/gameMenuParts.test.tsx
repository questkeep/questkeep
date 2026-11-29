import { describe, expect, it, vi } from "vitest";
import type { GameCopy } from "../bindings/GameCopy";
import { showInEntries } from "./gameMenuParts";

const copy = (id: string) => ({ id, source: id }) as GameCopy;

describe("showInEntries", () => {
  it("names the store for one copy", () => {
    const open = vi.fn<(copy: GameCopy) => void>();
    const [entry] = showInEntries([copy("steam")], (c) => c.source, open);
    expect(entry).toMatchObject({ label: "Show in steam" });
    if (entry?.kind === undefined) entry?.onSelect();
    expect(open).toHaveBeenCalledWith(copy("steam"));
  });

  it("puts several copies into a Show in store submenu", () => {
    const open = vi.fn<(copy: GameCopy) => void>();
    const entries = showInEntries([copy("steam"), copy("epic")], (c) => c.source, open);
    expect(entries).toHaveLength(1);
    const [entry] = entries;
    if (entry?.kind !== "submenu") throw new Error("expected a submenu");
    expect(entry.label).toBe("Show in store");
    const inside = entry.entries();
    expect(inside.map((e) => ("label" in e ? e.label : ""))).toEqual(["steam", "epic"]);
    const epic = inside[1];
    if (epic && (epic.kind === undefined || epic.kind === "item")) epic.onSelect();
    expect(open).toHaveBeenCalledWith(copy("epic"));
  });

  it("offers nothing without a launcher page", () => {
    expect(
      showInEntries(
        [],
        (c) => c.source,
        () => undefined,
      ),
    ).toEqual([]);
  });
});
