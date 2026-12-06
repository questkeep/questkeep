import { Show, createSignal } from "solid-js";
import { translator } from "../../i18n";
import { settingsAccounts } from "../../i18n/settingsAccounts";
import * as api from "../../lib/api";
import { errorMessage } from "../../lib/errors";
import { store } from "../../lib/store";
import { Modal } from "../Modal";

const tr = translator(settingsAccounts);

/**
 * "Write categories to <store>": gives Steam's collections or GOG Galaxy's tags the categories
 * the user set up here. The store's client must be closed, so while it runs a dialog asks the
 * user to close it and offers to try again.
 */
export function WriteCategories(props: { providerId: string; storeName: string }) {
  const [busy, setBusy] = createSignal(false);
  const [askToClose, setAskToClose] = createSignal(false);

  async function write() {
    setBusy(true);
    try {
      const outcome = await api.writeStoreCategories(props.providerId);
      if (outcome.status === "clientRunning") {
        setAskToClose(true);
      } else {
        setAskToClose(false);
        store.pushToast("info", tr("writeCategoriesDone", { name: props.storeName }));
      }
    } catch (error) {
      setAskToClose(false);
      store.pushToast("error", errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div class="account__options" data-write-categories={props.providerId}>
      <div>
        <button type="button" class="btn" disabled={busy()} onClick={() => void write()}>
          {busy() ? tr("writeCategoriesWorking") : tr("writeCategories", { name: props.storeName })}
        </button>
      </div>
      <p class="field__hint">{tr("writeCategoriesHint", { name: props.storeName })}</p>
      <Show when={askToClose()}>
        <Modal
          title={tr("writeCategoriesCloseTitle", { name: props.storeName })}
          narrow
          onClose={() => setAskToClose(false)}
        >
          <p class="confirm__message">
            {tr("writeCategoriesCloseBody", { name: props.storeName })}
          </p>
          <div class="form__actions">
            <button type="button" class="btn" onClick={() => setAskToClose(false)}>
              {tr("writeCategoriesCancel")}
            </button>
            <button
              type="button"
              class="btn btn--primary"
              data-autofocus
              disabled={busy()}
              onClick={() => void write()}
            >
              {tr("writeCategoriesRetry")}
            </button>
          </div>
        </Modal>
      </Show>
    </div>
  );
}
