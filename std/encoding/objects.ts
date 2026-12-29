// The objects that a format gives before they are checked against a type.

import { elementAt, jsonObject } from "../lang/native.ts";

/** An object with these keys and their values: the last one of a key that is there twice. */
export function objectOf(keys: readonly string[], values: readonly unknown[]): unknown {
  const made: unknown[] = [];
  jsonObject(keys, values, made);
  return elementAt(made, 0);
}
