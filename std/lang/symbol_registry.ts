// The symbols that `Symbol.for` gives (019 FR-001): one for each key, which a core keeps for ever. They are apart from
// `symbol.ts` so that only the programs that use them have the table.

import { Map } from "./collections.ts";
import { symbolOf } from "./native.ts";
import { toString } from "./symbol.ts";

const registered: Map<string, symbol> = new Map<string, symbol>();

function shared(key: string): symbol {
  const known = registered.get(key);
  if (known !== undefined) {
    return known;
  }
  const made = symbolOf(key);
  registered.set(key, made);
  return made;
}

// `for` cannot be the name of a function.
export { shared as for };

export function keyFor(sym: symbol): string | undefined {
  const key = sym.description;
  return key !== undefined && registered.get(key) === sym ? key : undefined;
}

/** Throws a `TypeError` with `message` when `value` is a symbol of the registry, which no weak collection takes. */
export function checkWeak<T>(value: T, message: string): void {
  if (typeof value === "symbol" && keyFor(value) !== undefined) {
    throw new TypeError(message);
  }
}

/** The same for the object to unregister others with. */
export function checkToken<T>(token: T): void {
  if (typeof token === "symbol") {
    checkWeak(token, `Invalid unregisterToken ('${toString(token)}')`);
  }
}
