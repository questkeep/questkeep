import { fireEvent, render, screen } from "@solidjs/testing-library";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as api from "../../lib/api";
import { store } from "../../lib/store";
import { WriteCategories } from "./WriteCategories";

vi.mock("../../lib/api");
vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (p: string) => p,
  invoke: vi.fn<() => void>(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn<() => void>() }));

beforeEach(() => {
  vi.clearAllMocks();
  store.reset();
  vi.mocked(api.listProviders).mockResolvedValue([]);
});

describe("WriteCategories", () => {
  it("offers the restore only when the store has a backup", () => {
    render(() => <WriteCategories providerId="steam" storeName="Steam" />);
    expect(screen.getByRole("button", { name: "Write categories to Steam" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Restore backup" })).toBeNull();
  });

  it("restores after asking, and asks to close a running client first", async () => {
    vi.mocked(api.restoreStoreCategories)
      .mockResolvedValueOnce({ status: "clientRunning" })
      .mockResolvedValueOnce({ status: "restored" });
    render(() => <WriteCategories providerId="steam" storeName="Steam" hasBackup />);
    await fireEvent.click(screen.getByRole("button", { name: "Restore backup" }));
    expect(api.restoreStoreCategories).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "Restore" }));
    expect(api.restoreStoreCategories).toHaveBeenCalledWith("steam");
    // Steam was running: trying again restores, not writes.
    await fireEvent.click(await screen.findByRole("button", { name: "Try again" }));
    await vi.waitFor(() => expect(api.restoreStoreCategories).toHaveBeenCalledTimes(2));
    expect(api.writeStoreCategories).not.toHaveBeenCalled();
    await vi.waitFor(() => expect(screen.queryByRole("button", { name: "Try again" })).toBeNull());
    expect(api.listProviders).toHaveBeenCalled();
  });
});
