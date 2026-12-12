import { Show, createSignal } from "solid-js";
import { translator } from "../../i18n";
import { settingsAccounts } from "../../i18n/settingsAccounts";
import * as api from "../../lib/api";
import { errorMessage } from "../../lib/errors";
import { store } from "../../lib/store";
import { ConfirmDialog } from "../ConfirmDialog";
import { Modal } from "../Modal";

const tr = translator(settingsAccounts);

type Action = "write" | "restore";

/**
 * "Write categories to <store>": gives Steam's collections or GOG Galaxy's tags the categories
 * the user set up here. The store keeps a backup from before the last write, which "Restore
 * backup" puts back after asking. The store's client must be closed for either, so while it runs
 * a dialog asks the user to close it and offers to try again.
 */
export function WriteCategories(props: {
  providerId: string;
  storeName: string;
  /** The store has a backup from the last write: shows the restore button. */
  hasBackup?: boolean;
}) {
  const [busy, setBusy] = createSignal<Action | null>(null);
  const [askToClose, setAskToClose] = createSignal<Action | null>(null);
  const [confirmRestore, setConfirmRestore] = createSignal(false);

  async function run(action: Action) {
    setBusy(action);
    try {
      const outcome =
        action === "write"
          ? await api.writeStoreCategories(props.providerId)
          : await api.restoreStoreCategories(props.providerId);
      if (outcome.status === "clientRunning") {
        setAskToClose(action);
        return;
      }
      setAskToClose(null);
      const done = action === "write" ? "writeCategoriesDone" : "restoreCategoriesDone";
      store.pushToast("info", tr(done, { name: props.storeName }));
      // A write may have made the backup the restore button needs.
      void store.loadProviders().catch(() => undefined);
    } catch (error) {
      setAskToClose(null);
      store.pushToast("error", errorMessage(error));
    } finally {
      setBusy(null);
    }
  }

  return (
    <div class="account__options" data-write-categories={props.providerId}>
      <div class="account__buttons">
        <button
          type="button"
          class="btn"
          disabled={busy() !== null}
          onClick={() => void run("write")}
        >
          {busy() === "write"
            ? tr("writeCategoriesWorking")
            : tr("writeCategories", { name: props.storeName })}
        </button>
        <Show when={props.hasBackup}>
          <button
            type="button"
            class="btn"
            disabled={busy() !== null}
            onClick={() => setConfirmRestore(true)}
          >
            {busy() === "restore" ? tr("restoreCategoriesWorking") : tr("restoreCategories")}
          </button>
        </Show>
      </div>
      <p class="field__hint">
        {tr(props.hasBackup ? "writeCategoriesHintRestore" : "writeCategoriesHint", {
          name: props.storeName,
        })}
      </p>
      <Show when={confirmRestore()}>
        <ConfirmDialog
          title={tr("restoreCategoriesTitle", { name: props.storeName })}
          message={tr("restoreCategoriesBody", { name: props.storeName })}
          confirmLabel={tr("restoreCategoriesConfirm")}
          onConfirm={() => void run("restore")}
          onClose={() => setConfirmRestore(false)}
        />
      </Show>
      <Show when={askToClose()}>
        {(action) => (
          <Modal
            title={tr("writeCategoriesCloseTitle", { name: props.storeName })}
            narrow
            onClose={() => setAskToClose(null)}
          >
            <p class="confirm__message">
              {tr("writeCategoriesCloseBody", { name: props.storeName })}
            </p>
            <div class="form__actions">
              <button type="button" class="btn" onClick={() => setAskToClose(null)}>
                {tr("writeCategoriesCancel")}
              </button>
              <button
                type="button"
                class="btn btn--primary"
                data-autofocus
                disabled={busy() !== null}
                onClick={() => void run(action())}
              >
                {tr("writeCategoriesRetry")}
              </button>
            </div>
          </Modal>
        )}
      </Show>
    </div>
  );
}
