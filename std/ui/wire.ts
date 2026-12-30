// The props of an island as JSON (043 `contracts/client-runtime.md`): `std/ui/client/values.ts` reads in the browser what
// JSON does not have.

/** What `JSON.stringify` writes in place of `value`, one that JSON does not have; it asks for each part again. */
export function wired(_name: string, value: unknown): unknown {
  // Its type is still `unknown` below, where an `i64` has every digit.
  const held = value;
  if (typeof value === "number") {
    return ofNumber(value, held);
  }
  if (typeof value === "bigint") {
    return String(value);
  }
  if (value instanceof Uint8Array) {
    return value.toBase64();
  }
  return value instanceof Map || value instanceof Set ? [...value] : value;
}

/** A number that is not finite, `-0` and an integer that a browser would round are objects with their text. */
function ofNumber(value: number, held: unknown): unknown {
  if (Object.is(value, -0)) {
    return { $n: "-0" };
  }
  const isExact =
    Number.isFinite(value) && (!Number.isInteger(value) || Number.isSafeInteger(value));
  if (isExact) {
    return value;
  }
  return { $n: Number.isFinite(value) ? JSON.stringify(held) : String(value) };
}
