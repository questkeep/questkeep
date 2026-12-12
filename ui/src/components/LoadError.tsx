import { ErrorBoundary, type JSX } from "solid-js";
import { translator } from "../i18n";
import { loadErrors } from "../i18n/loadErrors";
import { errorMessage } from "../lib/errors";
import { notify } from "../lib/store/notifications";
import { Modal } from "./Modal";

const tr = translator(loadErrors);

/**
 * What a page or dialog shows when it failed to load: "<name> couldn't load", the error's
 * message, where the details are, and Retry. The error goes to the notification bell (no
 * toast), like the app's other errors.
 */
export function LoadError(props: { name: string; error: unknown; onRetry: () => void }) {
  const heading = () => tr("couldntLoad", { name: props.name });
  const message = () => errorMessage(props.error);
  notify("error", "app", `${heading()}: ${message()}`);
  return (
    <section class="load-error" role="alert" aria-label={heading()}>
      <h2 class="load-error__title">{heading()}</h2>
      <p class="load-error__message">{message()}</p>
      <p class="muted">{tr("detailsInBell")}</p>
      <div class="load-error__actions">
        <button type="button" class="btn" data-autofocus onClick={() => props.onRetry()}>
          {tr("retry")}
        </button>
      </div>
    </section>
  );
}

/**
 * Shows `children`, or the error view when they fail to load: a render error or a resource
 * read in its error state. Retry builds them again, so their resources load again.
 */
export function LoadBoundary(props: { name: string; children: JSX.Element }) {
  return (
    <ErrorBoundary
      fallback={(error: unknown, reset) => (
        <LoadError name={props.name} error={error} onRetry={reset} />
      )}
    >
      {props.children}
    </ErrorBoundary>
  );
}

/** A dialog's {@link LoadBoundary}: the error view in a dialog of the same name. */
export function DialogBoundary(props: {
  name: string;
  onClose: () => void;
  children: JSX.Element;
}) {
  return (
    <ErrorBoundary
      fallback={(error: unknown, reset) => (
        <Modal title={props.name} onClose={() => props.onClose()}>
          <LoadError name={props.name} error={error} onRetry={reset} />
        </Modal>
      )}
    >
      {props.children}
    </ErrorBoundary>
  );
}
