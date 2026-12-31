// The values that go through the network and that JSON does not have: `crates/rtc-client/src/props.rs` writes the calls.

import { decimal } from "../../num/decimal.ts";

/** What a number that JSON would change is there: its text, under this name. */
const NUMBER = "$n";

interface Special {
  readonly $n: string;
}

export function number(value: number | Special | null): number {
  if (typeof value === "number") {
    return value;
  }
  return value === null ? NaN : Number(value.$n);
}

export function isNumber(value: unknown): boolean {
  return typeof value === "number" ||
    typeof value === "bigint" ||
    typeof value === "object" && value !== null && NUMBER in value;
}

/** A number of a server function, where one that JSON does not have is a text. */
export function numeric(value: number | string): number {
  return Number(value);
}

/** What `numeric` reads. */
export function numeral(value: number): number | string {
  return Number.isFinite(value) && !Object.is(value, -0)
    ? value
    : Object.is(value, -0)
    ? "-0"
    : String(value);
}

/** An integer of 64 bits, or a `bigint`, from what `digits` or the server writes. */
export function integer(value: number | string | Special): bigint {
  return BigInt(typeof value === "object" ? value.$n : value);
}

/** An integer of 64 bits, or a `bigint`, as the server functions take it. */
export function digits(value: bigint): string {
  return String(value);
}

/** A date from its text or its milliseconds; `null` is one that is not valid. */
export function date(value: string | number | null): Date {
  return new Date(value ?? NaN);
}

/** The milliseconds of a date, which are `null` in JSON when it is not valid. */
export function instant(value: Date): number {
  return value.getTime();
}

/** A `decimal` from its digits. */
export function exact(value: string): decimal {
  return decimal.parse(value);
}

export function isExact(value: unknown): boolean {
  return value instanceof decimal;
}

export function address(value: string): URL {
  return new URL(value);
}

export function bytes(value: string): Uint8Array {
  return Uint8Array.from(atob(value), (one) => one.charCodeAt(0));
}

export function base64(value: Uint8Array): string {
  let text = "";
  for (const one of value) {
    text += String.fromCharCode(one);
  }
  return btoa(text);
}
