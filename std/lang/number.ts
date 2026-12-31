// The members of `Number` (`contracts/language/api-number-math.md`). The rules for the names are those of `array.ts`.

import { digitsText, numberText } from "./intl.ts";
import {
  bigintFromString,
  bigintToString,
  integer,
  mathAbs,
  mathTrunc,
  numberParseFloat,
  numberParseInt,
  numberToExponential,
  numberToFixed,
  numberToPrecision,
  numberToString,
  stringSlice,
  textOf,
  toNumber,
} from "./native.ts";

export const EPSILON = 2.220446049250313e-16;
export const MAX_SAFE_INTEGER = 9007199254740991;
export const MAX_VALUE = 1.7976931348623157e308;
export const MIN_SAFE_INTEGER = -9007199254740991;
export const MIN_VALUE = 5e-324;
export const NEGATIVE_INFINITY = -1 / 0;
export const NaN = 0 / 0;
export const POSITIVE_INFINITY = 1 / 0;

/** For `toExponential`: as few digits as tell the number apart, and more than it admits. */
const SHORTEST = -1;
const TOO_MANY = 101;

/** Whether a number is neither infinite nor `NaN`. */
function isBounded(value: number): boolean {
  return value - value === 0;
}

// The value may be of a native type or of a union with some, which have no operators in common with a `number`.
export function isFinite<T>(value: T): boolean {
  return typeof value === "number" && isBounded(toNumber(value));
}

export function isInteger<T>(value: T): boolean {
  if (typeof value !== "number") {
    return false;
  }
  const number = toNumber(value);
  return isBounded(number) && mathTrunc(number) === number;
}

export function isNaN<T>(value: T): boolean {
  return typeof value === "number" && toNumber(value) !== toNumber(value);
}

export function isSafeInteger<T>(value: T): boolean {
  if (typeof value !== "number") {
    return false;
  }
  const number = toNumber(value);
  return mathTrunc(number) === number && mathAbs(number) <= MAX_SAFE_INTEGER;
}

export function parseFloat(text: string): number {
  return numberParseFloat(text);
}

export function parseInt(text: string, radix?: number): number {
  return numberParseInt(text, (radix ?? 0) | 0);
}

export function toExponential(self: number, digits?: number): string {
  if (digits === undefined) {
    return numberToExponential(self, SHORTEST);
  }
  const whole = integer(digits);
  return numberToExponential(self, whole < 0 ? TOO_MANY : whole);
}

export function toFixed(self: number, digits?: number): string {
  return numberToFixed(self, digits ?? 0);
}

export function toPrecision(self: number, precision?: number): string {
  return precision === undefined ? textOf(self) : numberToPrecision(self, precision);
}

export function toString$0(self: number): string {
  return textOf(self);
}

export function toString(self: number, radix?: number): string {
  return numberToString(self, radix ?? 10);
}

// Those whose name has `$long` are for an integer of 64 bits: a `number` does not hold all of them.

export function toFixed$long<T>(self: T, digits?: number): string {
  // The 0 has the decimals, and says no to a count out of the range.
  const zero = numberToFixed(0, digits ?? 0);
  return `${textOf(self)}${stringSlice(zero, 1, zero.length)}`;
}

export function toLocaleString$long<T>(
  self: T,
  locales?: Intl.LocalesArgument,
  options?: Intl.NumberFormatOptions,
): string {
  return digitsText(textOf(self), locales, options);
}

export function toString$long$0<T>(self: T): string {
  return textOf(self);
}

export function toString$long<T>(self: T, radix?: number): string {
  return bigintToString(bigintFromString(textOf(self)), radix ?? 10);
}

export function valueOf(self: number): number {
  return self;
}

export function toLocaleString(
  self: number,
  locales?: Intl.LocalesArgument,
  options?: Intl.NumberFormatOptions,
): string {
  return numberText(self, locales, options);
}
