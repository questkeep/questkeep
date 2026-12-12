import { createSignal } from "solid-js";
import type { Notification } from "../../bindings/Notification";
import type { NotificationLevel } from "../../bindings/NotificationLevel";
import type { NotificationSource } from "../../bindings/NotificationSource";
import { translator } from "../../i18n";
import { shellNotifications } from "../../i18n/shellNotifications";
import * as api from "../api";
import type { Toast } from "./types";

const trNotes = translator(shellNotifications);

/** Records an entry in the bell without a toast. Never fails or toasts: it is for errors. */
export function notify(
  level: NotificationLevel,
  source: NotificationSource,
  message: string,
  gameId: string | null = null,
) {
  void Promise.resolve()
    .then(() =>
      api.addNotification({
        level,
        source,
        title: trNotes(level === "error" ? "errorTitle" : "warningLabel"),
        message,
        gameId,
      }),
    )
    .catch(() => undefined);
}

/** Toasts and the bell's entries. */
export function createNotifications() {
  const [toasts, setToasts] = createSignal<Toast[]>([]);
  /** The bell's entries, newest first (kept by the core). */
  const [notifications, setNotifications] = createSignal<Notification[]>([]);
  /** Counts the requests to open the bell (shortcut, command bar, system notification). */
  const [bellRequests, setBellRequests] = createSignal(0);
  let toastSeq = 0;

  function dismissToast(id: number) {
    setToasts((list) => list.filter((t) => t.id !== id));
  }

  /** A toast only; errors the core reports are already in the bell. */
  function showToast(kind: Toast["kind"], message: string, action?: Toast["action"]) {
    const id = ++toastSeq;
    setToasts((list) => [...list.slice(-4), { id, kind, message, action }]);
    setTimeout(() => dismissToast(id), kind === "error" || action ? 8000 : 4500);
  }

  /** A toast; an error is also kept in the bell, as the app's own (the core records its own). */
  function pushToast(kind: Toast["kind"], message: string, action?: Toast["action"]) {
    showToast(kind, message, action);
    if (kind === "error") notify("error", "app", message);
  }

  async function loadNotifications() {
    try {
      setNotifications((await api.notifications()) ?? []);
    } catch {
      // The bell is secondary; a failing load must not add another error to it.
    }
  }

  /** Opens the bell when a system notification was shown while the window was in the background. */
  async function checkOpenNotifications() {
    try {
      if ((await api.takeOpenNotifications()) === true) setBellRequests((n) => n + 1);
    } catch {
      // Not important enough to report.
    }
  }

  /** Marks everything read (the list is optimistic; the core confirms with an event). */
  function markNotificationsRead() {
    if (!notifications().some((n) => !n.read)) return;
    setNotifications((list) => list.map((n) => (n.read ? n : { ...n, read: true })));
    void Promise.resolve()
      .then(() => api.markNotificationsRead())
      .catch(() => undefined);
  }

  function dismissNotification(id: string) {
    setNotifications((list) => list.filter((n) => n.id !== id));
    void Promise.resolve()
      .then(() => api.dismissNotification(id))
      .catch(() => undefined);
  }

  function clearNotifications() {
    setNotifications([]);
    void Promise.resolve()
      .then(() => api.clearNotifications())
      .catch(() => undefined);
  }

  return {
    setToasts,
    setNotifications,
    showToast,
    pushToast,
    loadNotifications,
    checkOpenNotifications,
    /** The members `store` hands out. */
    expose: {
      // notifications (the bell)
      notifications,
      bellRequests,
      showNotifications: () => setBellRequests((n) => n + 1),
      notify,
      loadNotifications,
      markNotificationsRead,
      dismissNotification,
      clearNotifications,
      // toasts
      toasts,
      pushToast,
      dismissToast,
    },
  };
}
