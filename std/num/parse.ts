// The integers written in a text (022 FR-002).

import { badRadix, notNumber, outOfRange } from "./errors.ts";
import { addOrNull, mulOrNull, subOrNull, wrapped } from "./native.ts";
import type { IntType, NumError } from "./types.ts";

const PLUS = 43;
const MINUS = 45;
const DIGIT_0 = 48;
const DIGIT_9 = 57;
const UPPER_A = 65;
const UPPER_Z = 90;
const LOWER_A = 97;
const LOWER_Z = 122;
const LOWER_E = 101;
const UPPER_E = 69;
const POINT = 46;
const TEN = 10;
const MAX_RADIX = 36;
const MIN_RADIX = 2;

/** The value of the digit with this code unit; `MAX_RADIX` for what is no digit in any radix. */
function digitOf(unit: number): number {
  if (unit >= DIGIT_0 && unit <= DIGIT_9) {
    return unit - DIGIT_0;
  }
  if (unit >= LOWER_A && unit <= LOWER_Z) {
    return unit - LOWER_A + TEN;
  }
  return unit >= UPPER_A && unit <= UPPER_Z ? unit - UPPER_A + TEN : MAX_RADIX;
}

function signLength(text: string): number {
  const first = text.charCodeAt(0);
  return first === PLUS || first === MINUS ? 1 : 0;
}

/** Whether a text is an optional sign and at least one digit, and nothing else. */
export function isInteger(text: string, radix: number): boolean {
  const start = signLength(text);
  for (let at = start; at < text.length; at++) {
    if (digitOf(text.charCodeAt(at)) >= radix) {
      return false;
    }
  }
  return text.length > start;
}

/** The place after the digits of `text` from `start`. */
function afterDigits(text: string, start: number): number {
  let at = start;
  while (at < text.length && digitOf(text.charCodeAt(at)) < TEN) {
    at++;
  }
  return at;
}

/** Whether a text is a number in decimal: a sign or not, digits with a point or without it, and an exponent or none. */
export function holdsNumber(text: string): boolean {
  const start = signLength(text);
  const point = afterDigits(text, start);
  const hasPoint = text.charCodeAt(point) === POINT;
  const end = hasPoint ? afterDigits(text, point + 1) : point;
  if (end - start === (hasPoint ? 1 : 0)) {
    return false;
  }
  const mark = text.charCodeAt(end);
  return end === text.length ||
    ((mark === LOWER_E || mark === UPPER_E) && isInteger(text.slice(end + 1), TEN));
}

/** Whether a text for `holdsNumber` has an exponent. */
export function hasExponent(text: string): boolean {
  return text.includes("e") || text.includes("E");
}

/** The integer that a text is for `isInteger`; `null` when a `T` does not hold it. */
export function integerOf<T extends IntType>(text: string, radix: i32): T | null {
  const isNegative = text.charCodeAt(0) === MINUS;
  const base = wrapped<i32, T>(radix);
  let total = wrapped<i32, T>(0);
  for (let at = signLength(text); at < text.length; at++) {
    const digit = wrapped<number, T>(digitOf(text.charCodeAt(at)));
    const moved = mulOrNull<T>(total, base);
    if (moved === null) {
      return null;
    }
    const next = isNegative ? subOrNull<T>(moved, digit) : addOrNull<T>(moved, digit);
    if (next === null) {
      return null;
    }
    total = next;
  }
  return total;
}

function checkRadix(radix: i32): void {
  if (radix < MIN_RADIX || radix > MAX_RADIX) {
    throw badRadix(radix);
  }
}

/** Why `integerOf` or `isInteger` found no `T` in a text. */
function failure(text: string, radix: i32, type: string): NumError {
  return isInteger(text, radix) ? outOfRange(text, type) : notNumber(text, type);
}

/** The integer that a text is, or the error that says why it is none. */
export function parsed<T extends IntType>(text: string, radix: i32, type: string): T | NumError {
  checkRadix(radix);
  const value = isInteger(text, radix) ? integerOf<T>(text, radix) : null;
  return value === null ? failure(text, radix, type) : value;
}
