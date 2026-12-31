// The members of `Object` (`contracts/language/api-object-function-symbol.md`).

import {
  elementAt,
  isFrozenValue,
  isList,
  keysOf,
  setFrozen,
  textOf,
  toNumber,
  valuesOf,
} from "./native.ts";

export function entries<Self, Held>(object: Self): [string, Held][] {
  const names = keysOf(object);
  const values = valuesOf<Self, Held>(object);
  const made: [string, Held][] = [];
  for (let index = 0; index < names.length; index += 1) {
    made.push([elementAt(names, index), elementAt(values, index)]);
  }
  return made;
}

/** The types already refuse a write, so only `isFrozen` sees the difference. */
export function freeze<Self>(object: Self): Self {
  setFrozen(object);
  return object;
}

export function hasOwn<Self, Key>(object: Self, key: Key): boolean {
  return propertyIsEnumerable(object, key) || (textOf(key) === "length" && isList(object));
}

/** Whether `for…in` gives the name `key`. The declarations have it in `Object.prototype` alone. */
export function propertyIsEnumerable<Self, Key>(object: Self, key: Key): boolean {
  const wanted = textOf(key);
  for (const name of keysOf(object)) {
    if (name === wanted) {
      return true;
    }
  }
  return false;
}

export function is<T>(first: T, second: T): boolean {
  const isSame = first === second;
  if (typeof first === "number" && typeof second === "number") {
    // The inverses tell 0 from -0, and only a NaN differs from itself.
    const one = toNumber(first);
    const other = toNumber(second);
    return isSame ? one !== 0 || 1 / one === 1 / other : one !== one && other !== other;
  }
  return isSame;
}

export function isFrozen<Self>(object: Self): boolean {
  return isFrozenValue(object);
}

export function keys<Self>(object: Self): string[] {
  return keysOf(object);
}

export function values<Self, Held>(object: Self): Held[] {
  return valuesOf<Self, Held>(object);
}
