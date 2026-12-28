import { type Accessor, createSignal, Errored, onSettled, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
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
  onSettled(() => notify("error", "app", `${heading()}: ${message()}`));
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
 * An error boundary whose retry builds `children` from scratch. The boundary's own reset only
 * runs again what threw, so a resource in the children would keep its failed load.
 */
function Retryable(props: {
  fallback: (error: Accessor<unknown>, retry: () => void) => JSX.Element;
  children: JSX.Element;
}) {
  const [attempt, setAttempt] = createSignal(1);
  return (
    <Show when={attempt()} keyed>
      {(_attempt) => (
        <Errored fallback={(error) => props.fallback(error, () => setAttempt((n) => n + 1))}>
          {props.children}
        </Errored>
      )}
    </Show>
  );
}

/**
 * Shows `children`, or the error view when they fail to load: a render error or a resource
 * read in its error state. Retry builds them again, so their resources load again, unless
 * `onRetry` does something else.
 */
export function LoadBoundary(props: { name: string; onRetry?: () => void; children: JSX.Element }) {
  return (
    <Retryable
      fallback={(error, retry) => (
        <LoadError name={props.name} error={error()} onRetry={() => (props.onRetry ?? retry)()} />
      )}
    >
      {props.children}
    </Retryable>
  );
}

/** A dialog's {@link LoadBoundary}: the error view in a dialog of the same name. */
export function DialogBoundary(props: {
  name: string;
  onClose: () => void;
  children: JSX.Element;
}) {
  return (
    <Retryable
      fallback={(error, retry) => (
        <Modal title={props.name} onClose={() => props.onClose()}>
          <LoadError name={props.name} error={error()} onRetry={retry} />
        </Modal>
      )}
    >
      {props.children}
    </Retryable>
  );
}
