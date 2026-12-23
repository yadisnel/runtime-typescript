// The members of `Number` (019 `contracts/api-number-math.md`). The rules for the names are those of `array.ts`.

import { numberText } from "./intl.ts";
import {
  integer,
  mathAbs,
  mathTrunc,
  numberParseFloat,
  numberParseInt,
  numberToExponential,
  numberToFixed,
  numberToPrecision,
  numberToString,
  textOf,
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

export function isFinite<T>(value: T): boolean {
  return typeof value === "number" && value - value === 0;
}

export function isInteger<T>(value: T): boolean {
  return typeof value === "number" && value - value === 0 && mathTrunc(value) === value;
}

export function isNaN<T>(value: T): boolean {
  return typeof value === "number" && value !== value;
}

export function isSafeInteger<T>(value: T): boolean {
  return (
    typeof value === "number" && mathTrunc(value) === value && mathAbs(value) <= MAX_SAFE_INTEGER
  );
}

export function parseFloat(text: string): number {
  return numberParseFloat(text);
}

export function parseInt(text: string, radix?: number): number {
  return numberParseInt(text, radix ?? 0);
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
