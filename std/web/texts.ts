// The value of a type from names with texts (048 FR-008): the parameters of a path, a query or a form. No program imports
// this file: the router of `rt:http` (033) does.

export { ValidationError } from "./validation_errors.ts";

import {
  addOrNull,
  fromTexts,
  fromValues,
  mulOrNull,
  requiredKeys,
  subOrNull,
  wrapped,
} from "./native.ts";
import { refine } from "./validation_custom.ts";
import { errorOf } from "./validation_errors.ts";

const ZERO = 0x30;
const NINE = 0x39;
const MINUS = 0x2d;
const PLUS = 0x2b;
const POINT = 0x2e;
const RADIX = 10;
const LEAST_I32: i64 = -0x8000_0000;
const GREATEST_I32: i64 = 0x7fff_ffff;
const GREATEST_U32: u64 = 0xffff_ffff;
const GREATEST_U8: u64 = 0xff;
const BYTE = -8;
const SHORT = 32;

/** The text of `name`, all of them in order when it has several, or `undefined`. */
function textsOf(names: readonly string[], values: readonly string[], name: string): unknown {
  const first = names.indexOf(name);
  if (first < 0) {
    return undefined;
  }
  const next = names.indexOf(name, first + 1);
  if (next < 0) {
    return values[first];
  }
  return values.filter((_, at) => names[at] === name);
}

function isDigit(unit: number): boolean {
  return unit >= ZERO && unit <= NINE;
}

/** The place after the digits of `text` from `at` on. */
function afterDigits(text: string, at: number): number {
  let end = at;
  while (isDigit(text.charCodeAt(end))) {
    end += 1;
  }
  return end;
}

/** The place after the digits of a number without zeros before it, or `at` when there are none. */
function afterWhole(text: string, at: number): number {
  return text.charCodeAt(at) === ZERO ? at + 1 : afterDigits(text, at);
}

/** The number that a text is as JSON writes it. */
function numberOf(text: string): number | null {
  const start = text.charCodeAt(0) === MINUS ? 1 : 0;
  let end = afterWhole(text, start);
  if (end === start) {
    return null;
  }
  if (text.charCodeAt(end) === POINT) {
    const from = end + 1;
    end = afterDigits(text, from);
    if (end === from) {
      return null;
    }
  }
  if (text.charAt(end).toLowerCase() === "e") {
    const sign = text.charCodeAt(end + 1);
    const from = end + (sign === PLUS || sign === MINUS ? 2 : 1);
    end = afterDigits(text, from);
    if (end === from) {
      return null;
    }
  }
  return end === text.length ? Number(text) : null;
}

/** The value of the digit at `at`. */
function digitAt<T>(text: string, at: number): T {
  return wrapped<number, T>(text.charCodeAt(at) - ZERO);
}

/** The integer with a sign that the digits of `text` are, or `null` out of the range of 64 bits. */
function signedOf(text: string, isNegative: boolean): i64 | null {
  const radix = wrapped<number, i64>(RADIX);
  let total: i64 = 0;
  for (let at = isNegative ? 1 : 0; at < text.length; at += 1) {
    const more = mulOrNull<i64>(total, radix);
    if (more === null) {
      return null;
    }
    const digit = digitAt<i64>(text, at);
    const next = isNegative ? subOrNull<i64>(more, digit) : addOrNull<i64>(more, digit);
    if (next === null) {
      return null;
    }
    total = next;
  }
  return total;
}

/** The same for one without a sign. */
function unsignedOf(text: string): u64 | null {
  const radix = wrapped<number, u64>(RADIX);
  let total: u64 = 0;
  for (let at = 0; at < text.length; at += 1) {
    const more = mulOrNull<u64>(total, radix);
    const next = more === null ? null : addOrNull<u64>(more, digitAt<u64>(text, at));
    if (next === null) {
      return null;
    }
    total = next;
  }
  return total;
}

/** Whether a type of `bits` bits with a sign has no place for `whole`. */
function isOutOfSigned(whole: i64, bits: i32): boolean {
  return bits === SHORT && (whole < LEAST_I32 || whole > GREATEST_I32);
}

/** The same for a type without a sign, whose `bits` are negative. */
function isOutOfUnsigned(whole: u64, bits: i32): boolean {
  return bits === BYTE ? whole > GREATEST_U8 : bits === -SHORT && whole > GREATEST_U32;
}

/** The integer that a text is, when a type with these bits has it: negative for a type without a sign. */
function wholeOf(text: string, bits: i32): i64 | null {
  const isNegative = bits > 0 && text.charCodeAt(0) === MINUS;
  const start = isNegative ? 1 : 0;
  const end = afterWhole(text, start);
  // `-0` is another text of 0.
  if (end === start || end !== text.length || (isNegative && text.charCodeAt(1) === ZERO)) {
    return null;
  }
  if (bits > 0) {
    const signed = signedOf(text, isNegative);
    return signed === null || isOutOfSigned(signed, bits) ? null : signed;
  }
  const unsigned = unsignedOf(text);
  return unsigned === null || isOutOfUnsigned(unsigned, bits) ? null : wrapped<u64, i64>(unsigned);
}

/** The `T` that `values`, each one with its name in `names`, are. Another throws a `ValidationError` with every issue. */
export function madeOfTexts<T>(names: readonly string[], values: readonly string[]): T {
  const parts: string[] = [];
  const texts = (name: string): unknown => textsOf(names, values, name);
  const made = fromTexts<T>(texts, numberOf, wholeOf, parts, refine);
  if (made === null) {
    throw errorOf(parts);
  }
  return made;
}

/**
 * The `T` whose properties have `values`, each one with its name in `names`, which are not checked: the caller knows that
 * they are of the type. A name that is not there gives `undefined`.
 */
export function madeOfValues<T>(names: readonly string[], values: readonly unknown[]): T {
  return fromValues<T>((name) => {
    const at = names.indexOf(name);
    return at < 0 ? undefined : values[at];
  });
}

/** The names of the properties that every `T` has with a value other than `undefined`, in the order of the type. */
export function requiredNames<T>(): readonly string[] {
  return requiredKeys<T>();
}
