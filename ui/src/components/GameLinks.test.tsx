import { fireEvent, render, screen } from "@solidjs/testing-library";
import { describe, expect, it, vi } from "vitest";
import { openUrl } from "@tauri-apps/plugin-opener";
import { GameLinks } from "./GameLinks";

vi.mock("../lib/api");
vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (p: string) => p,
  invoke: vi.fn<() => void>(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn<() => void>() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn<() => Promise<void>>() }));

describe("GameLinks of a combined game", () => {
  const main = [{ name: "Wiki", url: "https://wiki.example/game" }];
  const others = [
    { label: "Xbox", links: [{ name: "Store page", url: "https://xbox.example/game" }] },
  ];

  it("shows the main links as chips and the other copies' links in a menu under their name", async () => {
    render(() => <GameLinks links={main} others={others} />);
    expect(screen.getAllByRole("listitem", { name: "Wiki" }).length).toBeGreaterThan(0);
    expect(screen.queryByRole("menuitem", { name: "Store page" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "More links" }));
    expect(screen.getByText("Xbox")).toBeTruthy();
    await fireEvent.click(screen.getByRole("menuitem", { name: "Store page" }));
    expect(openUrl).toHaveBeenCalledWith("https://xbox.example/game");
  });

  it("has no extra button for a game without other copies' links", () => {
    render(() => <GameLinks links={main} />);
    expect(screen.queryByRole("button", { name: "More links" })).toBeNull();
  });
});
