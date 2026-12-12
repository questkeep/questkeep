import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createResource } from "solid-js";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as api from "../lib/api";
import { DialogBoundary, LoadBoundary } from "./LoadError";

vi.mock("../lib/api");

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(api.addNotification).mockResolvedValue(undefined as never);
});

/** Loads once per mount; the first load fails. */
function makeLoader() {
  let calls = 0;
  const load = vi.fn<() => Promise<string>>(async () => {
    calls++;
    if (calls === 1) throw "The database is locked.";
    return "Loaded fine";
  });
  function Loading() {
    const [data] = createResource(load);
    return <p>{data()}</p>;
  }
  return { load, Loading };
}

function Broken(): never {
  throw new Error("Bad data");
}

describe("LoadBoundary", () => {
  it("shows what failed, sends it to the bell and loads again on Retry", async () => {
    const { load, Loading } = makeLoader();
    render(() => (
      <LoadBoundary name="Statistics">
        <Loading />
      </LoadBoundary>
    ));
    const view = await screen.findByRole("alert", { name: "Statistics couldn't load" });
    expect(view).toHaveTextContent("The database is locked.");
    expect(view).toHaveTextContent("The details are in the notification bell.");
    expect(api.addNotification).toHaveBeenCalledWith(
      expect.objectContaining({
        level: "error",
        source: "app",
        message: "Statistics couldn't load: The database is locked.",
      }),
    );

    await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByText("Loaded fine")).toBeInTheDocument();
    expect(load).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("catches a render error too", async () => {
    render(() => (
      <LoadBoundary name="Activity">
        <Broken />
      </LoadBoundary>
    ));
    expect(await screen.findByRole("alert", { name: "Activity couldn't load" })).toHaveTextContent(
      "Bad data",
    );
  });
});

describe("DialogBoundary", () => {
  it("shows the error in a dialog of the same name that closes", async () => {
    const { Loading } = makeLoader();
    const onClose = vi.fn<() => void>();
    render(() => (
      <DialogBoundary name="Find duplicates" onClose={onClose}>
        <Loading />
      </DialogBoundary>
    ));
    const dialog = await screen.findByRole("dialog", { name: "Find duplicates" });
    expect(dialog).toHaveTextContent("Find duplicates couldn't load");
    await fireEvent.keyDown(dialog, { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
  });
});
