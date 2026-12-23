// The functions of the global scope (019 `contracts/api-globals.md`). The rules for the names are those of `array.ts`.

import { Date } from "./date.ts";
import {
  bigintFromNumber,
  bigintFromString,
  numberParseFloat,
  numberParseInt,
  stringUriDecode,
  stringUriEncode,
  symbolOf,
  textOf,
  toNumber,
} from "./native.ts";
import { toString as symbolText } from "./symbol.ts";

export function BigInt<T>(value: T): bigint {
  if (typeof value === "bigint") {
    return value;
  }
  if (typeof value === "number") {
    return bigintFromNumber(value);
  }
  if (typeof value === "string") {
    return bigintFromString(value);
  }
  return value ? 1n : 0n;
}

/** `Array(…)` without `new`, which makes the same array. */
export function Array<Made>(...items: Made[]): Made[] {
  return items;
}

/** `Date()` without `new`: the time now as text. */
export function Date$0(): string {
  return new Date().toString();
}

export function Boolean$0(): boolean {
  return false;
}

export function Boolean<T>(value: T): boolean {
  return value ? true : false;
}

export function Number$0(): number {
  return 0;
}

export function Number<T>(value: T): number {
  return toNumber(value);
}

export function String$0(): string {
  return "";
}

export function String<T>(value: T): string {
  return typeof value === "symbol" ? symbolText(value) : textOf(value);
}

export function Symbol$0(): symbol {
  return symbolOf(undefined);
}

export function Symbol<T>(description: T): symbol {
  return symbolOf(description);
}

export function decodeURI(uri: string): string {
  return stringUriDecode(uri, false);
}

export function decodeURIComponent(text: string): string {
  return stringUriDecode(text, true);
}

export function encodeURI(uri: string): string {
  return stringUriEncode(uri, false);
}

export function encodeURIComponent<T>(value: T): string {
  return stringUriEncode(textOf(value), true);
}

export function isFinite(value: number): boolean {
  return value - value === 0;
}

export function isNaN(value: number): boolean {
  return value !== value;
}

export function parseFloat(text: string): number {
  return numberParseFloat(text);
}

export function parseInt(text: string, radix?: number): number {
  return numberParseInt(text, radix ?? 0);
}
