import { describe, expect, it } from "vitest";
import { makeGame } from "../test-utils";
import { patchList } from "./listPatch";

const alpha = makeGame({ id: "a", name: "Alpha", sortingName: "Alpha", playtimeSeconds: 10 });
const beta = makeGame({ id: "b", name: "Beta", sortingName: "Beta", playtimeSeconds: 20 });
const gamma = makeGame({ id: "c", name: "Gamma", sortingName: "Gamma", playtimeSeconds: 30 });
const list = [alpha, beta, gamma];

describe("patchList", () => {
  it("replaces a changed game in place and keeps the others as they are", () => {
    const changed = { ...beta, favorite: true };
    const next = patchList(list, ["b"], [changed], "name");
    expect(next).toEqual([alpha, changed, gamma]);
    expect(next?.[0]).toBe(alpha);
    expect(next?.[2]).toBe(gamma);
  });

  it("leaves out a game that no longer matches the view", () => {
    expect(patchList(list, ["b"], [], "name")).toEqual([alpha, gamma]);
  });

  it("finds the entry of a changed store copy", () => {
    const [own] = alpha.copies;
    if (!own) throw new Error("makeGame gives every game its own copy");
    const combined = makeGame({
      id: "a",
      name: "Alpha",
      sortingName: "Alpha",
      copies: [
        { ...own, id: "a" },
        { ...own, id: "a2", source: "gog" },
      ],
    });
    const changed = { ...combined, installed: false };
    expect(patchList([combined, beta], ["a2"], [changed], "name")).toEqual([changed, beta]);
  });

  it("asks for a reload when a game joins the view or moves in its order", () => {
    expect(patchList(list, ["d"], [makeGame({ id: "d" })], "name")).toBeNull();
    expect(
      patchList(list, ["b"], [{ ...beta, name: "Zeta", sortingName: "Zeta" }], "name"),
    ).toBeNull();
    expect(patchList(list, ["b"], [{ ...beta, playtimeSeconds: 99 }], "playtime")).toBeNull();
    // The same change keeps its place when the view sorts by something else.
    expect(patchList(list, ["b"], [{ ...beta, playtimeSeconds: 99 }], "name")).not.toBeNull();
  });

  it("ignores changed games the view never showed", () => {
    expect(patchList(list, ["x"], [], "name")).toEqual(list);
  });
});
