import LoaderCircle from "@lucide/solid/icons/loader-circle";
import { createSignal, For, Show } from "solid-js";
import type { PluginPreview } from "../../bindings/PluginPreview";
import { translator } from "../../i18n";
import { settingsPlugins } from "../../i18n/settingsPlugins";
import { pluginBrowser } from "../../i18n/pluginBrowser";
import { pluginUpdates } from "../../i18n/pluginUpdates";
import type { PluginChanges } from "../../bindings/PluginChanges";
import { askedFor, askedLines, linkScheme } from "../../lib/pluginUpdates";
import { shellCommon } from "../../i18n/shellCommon";
import type { PluginFolder } from "../../bindings/PluginFolder";
import { errorMessage } from "../../lib/errors";
import { formatReleaseDate, formatSize } from "../../lib/format";
import {
  applyFolderChoice,
  approvedFolderChoices,
  installFolderMap,
  permissionsAsked,
  splitHttpRules,
  withFolderChoice,
  type FolderChoices,
} from "../../lib/plugins";
import { store } from "../../lib/store";
import { Modal } from "../Modal";
import { TrustedSurface } from "../TrustedSurface";
import { PluginFolderRow } from "./PluginFolderRow";
import { PluginIcon } from "./PluginIcon";
import { pickPluginFolder } from "./pluginFolderPicker";
import { ariaBool } from "../../lib/ariaBool";

const tr = translator(settingsPlugins);
const trCommon = translator(shellCommon);
const trRegistry = translator(pluginBrowser);
const trUpdates = translator(pluginUpdates);

/** What the registry adds to the preview of one of its versions. */
export interface RegistryExtras {
  released: string | null;
  notes: string | null;
  size: number;
  /** Installing it keeps the plugin from being updated automatically. */
  pinned: boolean;
  /** An installed version is newer: the plugin's data is backed up first. */
  downgrade: boolean;
  /** What this version asks for beyond the installed one. */
  changes?: PluginChanges;
}

interface PluginInstallDialogProps {
  /** The folder or file the plugin comes from (none for a registry download). */
  path?: string;
  /** Set for a version from the plugin registry. */
  registry?: RegistryExtras;
  plugin: PluginPreview;
  /** `folders`: what the user chose for the plugin's folders (key to path, blank for the default); undefined when nothing was changed. */
  onInstall: (folders?: Record<string, string>) => void | Promise<void>;
  onClose: () => void;
}

/**
 * Shows what a chosen plugin is (name, kinds, what its stores may reach) before it is installed.
 * Cancel has the focus, so Enter does not install by accident. While `onInstall` runs (a large
 * plugin takes a while to compile) the dialog stays open with a spinner in the Install button.
 * Drawn on a `TrustedSurface`: no theme can change what it shows. When the install replaces a
 * plugin from another source (registry or file), the folders the old copy could change files in
 * must be approved again, and the new permissions are listed.
 */
export function PluginInstallDialog(props: PluginInstallDialogProps) {
  const plugin = () => props.plugin;
  const [installing, setInstalling] = createSignal(false);
  const close = () => {
    if (!installing()) props.onClose();
  };
  async function install() {
    setInstalling(true);
    try {
      await props.onInstall(installFolderMap(effectiveChoices()));
    } finally {
      props.onClose();
    }
  }
  /** What the user picked for the plugin's folders here; the rest stays as the preview says. */
  const [choices, setChoices] = createSignal<FolderChoices>({});
  /** The installed copy from another source that this install replaces. */
  const replaces = () => plugin().replaces;
  /** Write folders of the replaced copy that the user approved again (by key). */
  const [approved, setApproved] = createSignal<ReadonlySet<string>>(new Set());
  const effectiveChoices = () => {
    const replaced = replaces();
    return replaced
      ? approvedFolderChoices(choices(), replaced.writeFolders, approved())
      : choices();
  };
  const folders = () =>
    plugin().folders.map((folder) => applyFolderChoice(folder, effectiveChoices()));
  function approve(key: string, on: boolean) {
    setApproved((current) => {
      const next = new Set(current);
      if (on) next.add(key);
      else next.delete(key);
      return next;
    });
  }
  const http = () => splitHttpRules(plugin().permissions.http);
  const original = (key: string) => plugin().folders.find((f) => f.key === key);

  async function chooseFolder(shown: PluginFolder) {
    const folder = original(shown.key);
    if (!folder) return;
    try {
      const path = await pickPluginFolder(folder.label, shown.exists ? shown.effectivePath : null);
      if (path !== null) setChoices((current) => withFolderChoice(current, folder, path));
    } catch (error) {
      store.pushToast("error", errorMessage(error));
    }
  }

  function useDefaultFolder(shown: PluginFolder) {
    const folder = original(shown.key);
    if (folder) setChoices((current) => withFolderChoice(current, folder, null));
  }

  const hasPermissions = () => permissionsAsked(plugin().permissions);
  /** A plugin that did not come through the reviewed registry and can run code. */
  const unreviewed = () => !props.registry && (plugin().stores > 0 || plugin().hasExtension);

  return (
    <TrustedSurface>
      <Modal title={tr("installTitle")} onClose={close}>
        <div class="plugin-preview">
          <div class="account__head">
            <PluginIcon src={plugin().icon} />
            <div class="account__info">
              <span class="account__name">
                {plugin().name} <span class="muted plugin__version">{plugin().version}</span>
              </span>
              <Show when={plugin().author}>
                {(author) => (
                  <span class="muted account__detail">{tr("by", { author: author() })}</span>
                )}
              </Show>
            </div>
            <Show when={plugin().stores > 0}>
              <span class="account__badge">{tr("kindStore")}</span>
            </Show>
            <Show when={plugin().hasExtension}>
              <span class="account__badge">{tr("kindExtension")}</span>
            </Show>
            <Show when={plugin().themes.length > 0}>
              <span class="account__badge">{tr("kindTheme")}</span>
            </Show>
          </div>
          <Show when={plugin().description}>
            {(description) => <p class="plugin__description">{description()}</p>}
          </Show>
          <Show when={unreviewed()}>
            <p class="plugin-preview__replaces" data-plugin-unreviewed role="alert">
              {tr("unreviewedWarning")}
            </p>
          </Show>
          <Show when={replaces()}>
            {(replaced) => (
              <div data-plugin-replaces>
                <p class="plugin-preview__replaces" role="alert">
                  {tr(replaced().fromRegistry ? "replacesRegistry" : "replacesLocal", {
                    name: replaced().name,
                    version: replaced().version,
                  })}
                </p>
                <Show
                  when={
                    replaced().writeFolders.length > 0 || askedLines(replaced().changes).length > 0
                  }
                >
                  <span class="plugin__perm-title">{tr("approveAgain")}</span>
                  <ul class="plugin__perms selectable" data-plugin-approve-again>
                    <For each={replaced().writeFolders}>
                      {(folder) => (
                        <li>
                          <label class="check">
                            <input
                              type="checkbox"
                              checked={approved().has(folder.key)}
                              onChange={(event) => approve(folder.key, event.currentTarget.checked)}
                            />
                            <span>
                              {tr("approveFolder", {
                                label: folder.label,
                                path: folder.path ?? "",
                              })}
                            </span>
                          </label>
                        </li>
                      )}
                    </For>
                    <For each={askedLines(replaced().changes)}>{(line) => <li>{line}</li>}</For>
                  </ul>
                  <Show when={replaced().writeFolders.length > 0}>
                    <p class="muted">{tr("approveFolderHint")}</p>
                  </Show>
                </Show>
              </div>
            )}
          </Show>
          <Show when={!replaces() && plugin().installedVersion}>
            {(version) => (
              <p class="plugin-preview__replaces">
                {tr("installReplaces", { version: version() })}
              </p>
            )}
          </Show>
          <Show when={props.registry?.changes?.needsReview ? props.registry.changes : null}>
            {(changes) => (
              <p class="plugin-preview__replaces" data-plugin-needs-review>
                {trUpdates("reviewNeeded", { what: askedFor(changes()) })}
              </p>
            )}
          </Show>
          <Show when={props.registry?.downgrade}>
            <p class="plugin-preview__replaces">{trRegistry("downgradeNotice")}</p>
          </Show>
          <Show when={props.registry?.pinned}>
            <p class="plugin-preview__replaces">{trRegistry("pinNotice")}</p>
          </Show>
          <dl class="plugin__details">
            <Show when={props.path}>
              {(path) => (
                <>
                  <dt>{tr("source")}</dt>
                  <dd class="selectable plugin-preview__path">{path()}</dd>
                </>
              )}
            </Show>
            <Show when={props.registry}>
              {(registry) => (
                <>
                  <Show when={registry().released}>
                    {(released) => (
                      <>
                        <dt>{trRegistry("released")}</dt>
                        <dd>{formatReleaseDate(released())}</dd>
                      </>
                    )}
                  </Show>
                  <dt>{trRegistry("size")}</dt>
                  <dd>{formatSize(registry().size)}</dd>
                  <Show when={registry().notes}>
                    {(notes) => (
                      <>
                        <dt>{trRegistry("notes")}</dt>
                        <dd class="plugin-prose">{notes()}</dd>
                      </>
                    )}
                  </Show>
                </>
              )}
            </Show>
            <Show when={plugin().themes.length > 0}>
              <dt>{tr("installThemes")}</dt>
              <dd class="selectable">{plugin().themes.join(", ")}</dd>
            </Show>
            <Show when={plugin().stores > 0}>
              <dt>{tr("permissions")}</dt>
              <dd>
                <Show
                  when={hasPermissions()}
                  fallback={<span class="muted">{tr("noPermissions")}</span>}
                >
                  <Show when={plugin().permissions.filesystem || plugin().permissions.registry}>
                    <ul class="plugin__perms selectable" data-plugin-broad-access>
                      <Show when={plugin().permissions.filesystem}>
                        <li>{tr("permFilesystem")}</li>
                      </Show>
                      <Show when={plugin().permissions.registry}>
                        <li>{tr("permRegistry")}</li>
                      </Show>
                    </ul>
                  </Show>
                  <Show when={plugin().permissions.read.length > 0}>
                    <span class="plugin__perm-title">{tr("readFolders")}</span>
                    <ul class="plugin__perms selectable">
                      <For each={plugin().permissions.read}>{(path) => <li>{path}</li>}</For>
                    </ul>
                  </Show>
                  <Show when={plugin().permissions.folders.length > 0}>
                    <ul class="plugin__perms selectable" data-plugin-folder-requests>
                      <For each={plugin().permissions.folders}>
                        {(folder) => (
                          <li>
                            {tr(folder.write ? "folderRequestWrite" : "folderRequest", {
                              label: folder.label,
                            })}
                          </li>
                        )}
                      </For>
                    </ul>
                  </Show>
                  <Show when={http().web.length > 0}>
                    <span class="plugin__perm-title">{tr("httpHosts")}</span>
                    <ul class="plugin__perms selectable">
                      <For each={http().web}>{(host) => <li>{host}</li>}</For>
                    </ul>
                  </Show>
                  <Show when={http().local.length > 0}>
                    <span class="plugin__perm-title">{tr("httpLocal")}</span>
                    <p class="plugin__perms selectable" data-plugin-local-http>
                      {http().local.join(" · ")}
                    </p>
                  </Show>
                  <Show when={plugin().permissions.login.length > 0}>
                    <span class="plugin__perm-title">{tr("permLogin")}</span>
                    <ul class="plugin__perms selectable" data-plugin-login-domains>
                      <For each={plugin().permissions.login}>{(domain) => <li>{domain}</li>}</For>
                    </ul>
                  </Show>
                  <Show when={plugin().permissions.launcher.length > 0}>
                    <span class="plugin__perm-title">{tr("permLauncher")}</span>
                    <ul class="plugin__perms selectable" data-plugin-launcher-names>
                      <For each={plugin().permissions.launcher}>{(name) => <li>{name}</li>}</For>
                    </ul>
                  </Show>
                  <Show when={plugin().permissions.uriSchemes.length > 0}>
                    <span class="plugin__perm-title">{tr("permUriSchemes")}</span>
                    <p class="plugin__perms selectable" data-plugin-uri-schemes>
                      {plugin().permissions.uriSchemes.map(linkScheme).join(" · ")}
                    </p>
                  </Show>
                </Show>
              </dd>
            </Show>
          </dl>
          <Show when={folders().length > 0}>
            <div class="plugin-folders" data-plugin-folders>
              <span class="plugin__perm-title">{tr("installFolders")}</span>
              <p class="muted plugin-folders__intro">{tr("installFoldersHint")}</p>
              {/* By position, so a row (and its focus) stays while its folder changes. */}
              <For keyed={false} each={folders()}>
                {(folder) => (
                  <PluginFolderRow
                    folder={folder()}
                    disabled={false}
                    unusableNote={tr("installFolderLater")}
                    onChoose={(shown) => void chooseFolder(shown)}
                    onUseDefault={useDefaultFolder}
                  />
                )}
              </For>
            </div>
          </Show>
          <p class="muted plugin-preview__trust">{tr("installMessage")}</p>
        </div>
        <div class="form__actions">
          <button type="button" class="btn" data-autofocus disabled={installing()} onClick={close}>
            {trCommon("cancel")}
          </button>
          <button
            type="button"
            class="btn btn--primary"
            disabled={installing()}
            aria-busy={ariaBool(installing())}
            onClick={() => void install()}
          >
            <Show when={installing()}>
              <LoaderCircle class="icon icon--spin" aria-hidden="true" />
            </Show>
            {replaces() ? tr("replaceConfirm") : tr("installConfirm")}
          </button>
        </div>
      </Modal>
    </TrustedSurface>
  );
}
