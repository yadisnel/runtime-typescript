// Whether two values are the same by what they have inside.

import { BTreeMap, HashMap, HashSet } from "rt:collections";

import { ArrayBuffer, View } from "../lang/array_buffer.ts";
import type { Uint8Array } from "../lang/typed_arrays.ts";
import { Blob, viewed } from "../web/blob.ts";

/** Two objects being compared, one inside of the other: a cycle of one has to be a cycle of the other. */
type Pair = readonly [object, object];

/** How two values are compared. */
export type Mode = /** Every field of both, where one that is `undefined` is as one that is missing. */


  | "equal"
  | /** Every field of both, `undefined` ones too. */
    "strict"
  | /** Only the fields of the expected value. */
    "partial";

type Entries = [unknown, unknown][];

/** What a collection holds, or `null` for another object. */
export function entriesOf(value: object): {
  kind: string;
  entries: Entries;
  isOrdered: boolean;
} | null {
  if (value instanceof Map) {
    return { kind: "Map", entries: [...value.entries()], isOrdered: false };
  }
  if (value instanceof HashMap) {
    return { kind: "HashMap", entries: [...value.entries()], isOrdered: false };
  }
  if (value instanceof BTreeMap) {
    return { kind: "BTreeMap", entries: [...value.entries()], isOrdered: true };
  }
  if (value instanceof Set) {
    return {
      kind: "Set",
      entries: [...value.values()].map((item) => [item, item]),
      isOrdered: false,
    };
  }
  if (value instanceof HashSet) {
    return {
      kind: "HashSet",
      entries: [...value.values()].map((item) => [item, item]),
      isOrdered: false,
    };
  }
  if (value instanceof Headers) {
    return { kind: "Headers", entries: [...value.entries()], isOrdered: true };
  }
  if (value instanceof FormData) {
    return { kind: "FormData", entries: [...value.entries()], isOrdered: true };
  }
  return null;
}

/** The name of the class of an object of the language. */
export function kindOf(value: object): string {
  return Object.prototype.toString.call(value).slice("[object ".length, -1);
}

/** The bytes of a buffer, of a view of one or of a blob, or `null` for another object. */
export function bytesOf(value: object): Uint8Array | null {
  if (value instanceof Blob) {
    return Blob.bytesOf$(value);
  }
  return value instanceof ArrayBuffer || value instanceof View ? viewed(value) : null;
}

/** What a blob has besides its bytes: its type, and the name of a file. */
export function labelOf(value: object): string {
  if (!(value instanceof Blob)) {
    return "";
  }
  const name = value instanceof File ? value.name : "";
  return ` ${JSON.stringify([value.type, name])}`;
}

function areBytesEqual(given: object, expected: object): boolean {
  const [own, asked] = [bytesOf(given), bytesOf(expected)];
  return own !== null &&
    asked !== null &&
    kindOf(given) === kindOf(expected) &&
    labelOf(given) === labelOf(expected) &&
    own.length === asked.length &&
    asked.every((byte, at) => own[at] === byte);
}

/** The names and the values of the fields of an object. */
export function fieldsOf(value: object): Map<string, unknown> {
  return new Map(Object.entries<unknown>(value));
}

function areListsEqual(
  given: readonly unknown[],
  expected: readonly unknown[],
  mode: Mode,
  around: readonly Pair[],
): boolean {
  return given.length === expected.length &&
    expected.every((item, at) => areEqual(given[at], item, mode, around));
}

function areEntriesEqual(
  given: Entries,
  expected: Entries,
  mode: Mode,
  around: readonly Pair[],
): boolean {
  const left = [...given];
  return given.length === expected.length && expected.every(([key, value]) => {
    const at = left.findIndex(([other, held]) =>
      areEqual(other, key, mode, around) && areEqual(held, value, mode, around));
    if (at >= 0) {
      left.splice(at, 1);
    }
    return at >= 0;
  });
}

function areFieldsEqual(
  given: object,
  expected: object,
  mode: Mode,
  around: readonly Pair[],
): boolean {
  const [own, asked] = [fieldsOf(given), fieldsOf(expected)];
  for (const [name, value] of asked) {
    const isMissing = !own.has(name) && (value !== undefined || mode === "strict");
    if (isMissing || !areEqual(own.get(name), value, mode, around)) {
      return false;
    }
  }
  if (mode !== "partial") {
    for (const [name, value] of own) {
      if (!asked.has(name) && (value !== undefined || mode === "strict")) {
        return false;
      }
    }
  }
  // An object of a class may keep its value in fields that nobody sees: its text and its JSON tell it.
  return asked.size > 0 ||
    own.size > 0 ||
    (String(given) === String(expected) && JSON.stringify(given) === JSON.stringify(expected));
}

function areObjectsEqual(
  given: object,
  expected: object,
  mode: Mode,
  around: readonly Pair[],
): boolean {
  if (Array.isArray(given) || Array.isArray(expected)) {
    return Array.isArray(given) &&
      Array.isArray(expected) &&
      areListsEqual(given, expected, mode, around);
  }
  if (given instanceof Date || expected instanceof Date) {
    return given instanceof Date &&
      expected instanceof Date &&
      Object.is(given.getTime(), expected.getTime());
  }
  if (bytesOf(given) !== null || bytesOf(expected) !== null) {
    return areBytesEqual(given, expected);
  }
  if (given instanceof Error || expected instanceof Error) {
    return given instanceof Error &&
      expected instanceof Error &&
      given.name === expected.name &&
      given.message === expected.message &&
      given.code === expected.code;
  }
  const [own, asked] = [entriesOf(given), entriesOf(expected)];
  if (own !== null || asked !== null) {
    if (own === null || asked === null || own.kind !== asked.kind) {
      return false;
    }
    return own.isOrdered
      ? areListsEqual(own.entries, asked.entries, mode, around)
      : areEntriesEqual(own.entries, asked.entries, mode, around);
  }
  return areFieldsEqual(given, expected, mode, around);
}

/** Whether a value has inside what is expected. A NaN is as a NaN, and 0 is not as -0. */
export function areEqual(
  given: unknown,
  expected: unknown,
  mode: Mode,
  around: readonly Pair[] = [],
): boolean {
  if (Object.is(given, expected)) {
    return true;
  }
  if (
    typeof given !== "object" || typeof expected !== "object" || given === null || expected === null
  ) {
    return false;
  }
  const isOpen = around.some(([one, other]) => one === given && other === expected);
  return isOpen || areObjectsEqual(given, expected, mode, [...around, [given, expected]]);
}
