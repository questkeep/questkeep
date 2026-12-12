/** The result of a call, or null when it fails. */
export function optional<T>(call: () => Promise<T>): Promise<T | null> {
  return Promise.resolve()
    .then(call)
    .catch(() => null);
}
