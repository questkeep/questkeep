/**
 * A yes/no value for attributes that spell it out (`aria-expanded="false"`, `draggable="true"`).
 * Solid treats a plain boolean as "attribute there or not". `undefined` leaves the attribute out.
 */
export function ariaBool(value: boolean): "true" | "false";
export function ariaBool(value: boolean | undefined): "true" | "false" | undefined;
export function ariaBool(value: boolean | undefined): "true" | "false" | undefined {
  return value === undefined ? undefined : value ? "true" : "false";
}
