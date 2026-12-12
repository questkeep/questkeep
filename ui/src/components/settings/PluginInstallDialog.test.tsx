import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PluginPreview } from "../../bindings/PluginPreview";
import { makeFolder, makePreview, NO_CHANGES } from "../../test-utils";
import { setTrustedSurfaceShadow } from "../TrustedSurface";
import { PluginInstallDialog } from "./PluginInstallDialog";

vi.mock("../../lib/api");
vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (p: string) => p,
  invoke: vi.fn<() => void>(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn<() => void>() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn<() => void>() }));

const permissions = (over: Partial<PluginPreview["permissions"]> = {}) => ({
  read: [],
  http: [],
  folders: [],
  filesystem: false,
  registry: false,
  launcher: [],
  login: [],
  uriSchemes: [],
  ...over,
});

const GAMES = "D:\\Games\\Mods";
const writeFolder = makeFolder({
  key: "games",
  label: "Mod folder",
  write: true,
  mount: "/games",
  path: GAMES,
  effectivePath: GAMES,
  exists: true,
});

function show(preview: PluginPreview) {
  const onInstall = vi.fn<(folders?: Record<string, string>) => void>();
  render(() => (
    <PluginInstallDialog
      path="C:\\Dev\\mods"
      plugin={preview}
      onInstall={onInstall}
      onClose={() => undefined}
    />
  ));
  return { dialog: within(screen.getByRole("dialog")), onInstall };
}

describe("PluginInstallDialog", () => {
  it("lists local http rules and link schemes on lines of their own", () => {
    const { dialog } = show(
      makePreview({
        stores: 1,
        permissions: permissions({
          http: ["api.example.com", "http://127.0.0.1:8080", "http://192.168.1.20"],
          uriSchemes: ["curseforge", "steam"],
        }),
      }),
    );
    expect(dialog.getByText("May contact these web hosts")).toBeVisible();
    expect(dialog.getByText("api.example.com")).toBeVisible();
    expect(dialog.getByText("Talks to programs on this PC or your local network")).toBeVisible();
    expect(dialog.getByText("http://127.0.0.1:8080 · http://192.168.1.20")).toBeVisible();
    expect(dialog.getByText("May open these kinds of links")).toBeVisible();
    expect(dialog.getByText("curseforge:// · steam://")).toBeVisible();
  });

  it("asks again for the write folders of a registry plugin a local copy replaces", async () => {
    const { dialog, onInstall } = show(
      makePreview({
        stores: 1,
        installedVersion: "1.0.0",
        permissions: permissions({
          folders: [{ key: "games", label: "Mod folder", hint: null, default: null, write: true }],
          http: ["new.example.com"],
        }),
        folders: [writeFolder],
        replaces: {
          name: "Mods",
          version: "1.0.0",
          fromRegistry: true,
          writeFolders: [writeFolder],
          changes: { ...NO_CHANGES, newHttp: ["new.example.com"], needsReview: true },
        },
      }),
    );
    expect(dialog.getByText(/^This replaces Mods/)).toHaveTextContent(
      "This replaces Mods 1.0.0 from the plugin registry. It keeps that plugin's data and saved sign-ins. A backup of its data is made first.",
    );
    expect(dialog.queryByText(/Replaces the installed version/)).toBeNull();
    expect(dialog.getByText("Approve again:")).toBeVisible();
    expect(dialog.getByText("web access to new.example.com")).toBeVisible();
    const approve = dialog.getByRole("checkbox", {
      name: `May change files in Mod folder: ${GAMES}`,
    });
    expect(approve).not.toBeChecked();

    // Not approved: the folder goes back to the default.
    const confirm = dialog.getByRole("button", { name: "Replace and install" });
    await fireEvent.click(confirm);
    await waitFor(() => expect(onInstall).toHaveBeenCalledWith({ games: "" }));
  });

  it("keeps an approved write folder", async () => {
    const { dialog, onInstall } = show(
      makePreview({
        stores: 1,
        folders: [writeFolder],
        replaces: {
          name: "Mods",
          version: "2.0.0",
          fromRegistry: false,
          writeFolders: [writeFolder],
          changes: NO_CHANGES,
        },
      }),
    );
    expect(dialog.getByText(/^This replaces Mods/)).toHaveTextContent(
      "This replaces Mods 2.0.0, which was installed from a file or folder.",
    );
    await fireEvent.click(dialog.getByRole("checkbox", { name: /May change files in Mod folder/ }));
    await fireEvent.click(dialog.getByRole("button", { name: "Replace and install" }));
    await waitFor(() => expect(onInstall).toHaveBeenCalledWith({ games: GAMES }));
  });

  it("says Install for an ordinary update", () => {
    const { dialog } = show(makePreview({ installedVersion: "1.0.0" }));
    expect(dialog.getByText("Replaces the installed version 1.0.0.")).toBeVisible();
    expect(dialog.getByRole("button", { name: "Install" })).toBeVisible();
  });
});

describe("TrustedSurface", () => {
  beforeEach(() => setTrustedSurfaceShadow(true));
  afterEach(() => {
    setTrustedSurfaceShadow(false);
    for (const node of document.head.querySelectorAll("style")) node.remove();
  });

  it("draws the dialog in a shadow root that theme CSS does not reach", () => {
    const app = document.createElement("style");
    app.textContent = ":root { --qk-color-text: #eeeeee; } .modal { color: var(--qk-color-text); }";
    const theme = document.createElement("style");
    theme.id = "qk-theme";
    theme.textContent = ".plugin__perms { display: none; }";
    document.head.append(app, theme);

    const { unmount } = render(() => (
      <PluginInstallDialog
        plugin={makePreview({ stores: 1, permissions: permissions({ http: ["a.example"] }) })}
        onInstall={() => undefined}
        onClose={() => undefined}
      />
    ));
    // Not in the page's own tree: page queries do not see it.
    expect(screen.queryByRole("dialog")).toBeNull();
    const host = document.querySelector<HTMLElement>("[data-trusted-surface]");
    const shadow = host?.shadowRoot;
    expect(shadow).toBeTruthy();
    expect(within(shadow as unknown as HTMLElement).getByText("a.example")).toBeTruthy();
    const css = shadow?.querySelector("style")?.textContent ?? "";
    expect(css).toContain(":host {");
    expect(css).toContain(".modal { color: var(--qk-color-text); }");
    expect(css).not.toContain("display: none");
    expect(host?.dataset.theme).toBe("questkeep");
    expect(host?.style.getPropertyPriority("display")).toBe("important");
    unmount();
    expect(document.querySelector("[data-trusted-surface]")).toBeNull();
  });

  it("closes on Esc and keeps Tab inside, although the host stops keys", () => {
    const onClose = vi.fn<() => void>();
    const { unmount } = render(() => (
      <PluginInstallDialog
        plugin={makePreview({ stores: 1, permissions: permissions() })}
        onInstall={() => undefined}
        onClose={onClose}
      />
    ));
    const shadow = document.querySelector<HTMLElement>("[data-trusted-surface]")?.shadowRoot;
    const dialog = shadow?.querySelector<HTMLElement>("[role=dialog]");
    const buttons = [...(dialog?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
    const last = buttons.at(-1);
    last?.focus();
    const tab = new KeyboardEvent("keydown", {
      key: "Tab",
      bubbles: true,
      composed: true,
      cancelable: true,
    });
    last?.dispatchEvent(tab);
    expect(tab.defaultPrevented).toBe(true);
    expect(shadow?.activeElement).toBe(buttons[0]);
    buttons[0]?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true, composed: true }),
    );
    expect(onClose).toHaveBeenCalledTimes(1);
    unmount();
  });
});
