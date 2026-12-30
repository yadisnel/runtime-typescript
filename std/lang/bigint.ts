// The members of `BigInt` (`contracts/language/api-number-math.md`). The rules for the names are those of `array.ts`.

import { numberText } from "./intl.ts";
import { bigintToString, bigintUnary, integer, textOf } from "./native.ts";

const AS_INT = 2;
const AS_UINT = 3;

export function asIntN(bits: number, value: bigint): bigint {
  return bigintUnary(AS_INT, integer(bits), value);
}

export function asUintN(bits: number, value: bigint): bigint {
  return bigintUnary(AS_UINT, integer(bits), value);
}

export function toString$0(self: bigint): string {
  return textOf(self);
}

export function toString(self: bigint, radix?: number): string {
  return bigintToString(self, radix ?? 10);
}

export function valueOf(self: bigint): bigint {
  return self;
}

export function toLocaleString(
  self: bigint,
  locales?: Intl.LocalesArgument,
  options?: Intl.NumberFormatOptions,
): string {
  return numberText(self, locales, options);
}
