// The functions of the global scope (`contracts/language/api-globals.md`). The rules for the names are those of `array.ts`.

import { Copied, Rehashed, Uncloneable } from "./collections.ts";
import { Date } from "./date.ts";
import {
  bigintFromNumber,
  bigintFromString,
  cloneList,
  elementAt,
  integer,
  numberParseFloat,
  numberParseInt,
  stringUriDecode,
  stringUriEncode,
  symbolOf,
  textOf,
  timerClear,
  timerIsLive,
  timerNew,
  timerWait,
  toNumber,
} from "./native.ts";
import { toString as symbolText } from "./symbol.ts";

/** The longest delay of a timer: one out of the range from 1 to it is of 1 ms. */
const MAX_DELAY = 2_147_483_647;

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

export function clearInterval(id: number | undefined): void {
  clearTimeout(id);
}

export function clearTimeout(id: number | undefined): void {
  if (id !== undefined) {
    timerClear(id);
  }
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
  return numberParseInt(text, (radix ?? 0) | 0);
}

/** The copy of a value in a list is that of a list with it, whatever its type is. */
export function structuredClone<T>(value: T): T {
  const made: Copied[] = [];
  const copy = cloneList(made, [value]);
  for (const part of made) {
    if (part instanceof Rehashed) {
      part.rehash();
    } else if (part instanceof Uncloneable) {
      const error = new TypeError("structuredClone cannot copy a weak reference");
      error.code = "ERR_NOT_CLONEABLE";
      throw error;
    }
  }
  return elementAt(copy, 0);
}

export function queueMicrotask(callback: () => void): void {
  unattended(runLater(callback));
}

/** Leaves `_task` to itself: when it fails, nothing handles its promise, so the core reports the error and goes on. */
function unattended(_task: Promise<void>): void {}

async function runLater(callback: () => void): Promise<void> {
  await undefined;
  callback();
}

// The timers. The declarations give the call one type argument, `Given`, the tuple of what the handler takes; the
// types after it are those of the arguments. A call with more of them does not compile.

export function setInterval$1(handler: () => void): number {
  return startInterval(handler, undefined);
}

export function setInterval$2(handler: () => void, timeout: number | undefined): number {
  return startInterval(handler, timeout);
}

export function setInterval$3<Given, A>(
  handler: (a: A) => void,
  timeout: number | undefined,
  a: A,
): number {
  return startInterval(() => handler(a), timeout);
}

export function setInterval$4<Given, A, B>(
  handler: (a: A, b: B) => void,
  timeout: number | undefined,
  a: A,
  b: B,
): number {
  return startInterval(() => handler(a, b), timeout);
}

export function setInterval$5<Given, A, B, C>(
  handler: (a: A, b: B, c: C) => void,
  timeout: number | undefined,
  a: A,
  b: B,
  c: C,
): number {
  return startInterval(() => handler(a, b, c), timeout);
}

export function setInterval$6<Given, A, B, C, D>(
  handler: (a: A, b: B, c: C, d: D) => void,
  timeout: number | undefined,
  a: A,
  b: B,
  c: C,
  d: D,
): number {
  return startInterval(() => handler(a, b, c, d), timeout);
}

export function setTimeout$1(handler: () => void): number {
  return startTimeout(handler, undefined);
}

export function setTimeout$2(handler: () => void, timeout: number | undefined): number {
  return startTimeout(handler, timeout);
}

export function setTimeout$3<Given, A>(
  handler: (a: A) => void,
  timeout: number | undefined,
  a: A,
): number {
  return startTimeout(() => handler(a), timeout);
}

export function setTimeout$4<Given, A, B>(
  handler: (a: A, b: B) => void,
  timeout: number | undefined,
  a: A,
  b: B,
): number {
  return startTimeout(() => handler(a, b), timeout);
}

export function setTimeout$5<Given, A, B, C>(
  handler: (a: A, b: B, c: C) => void,
  timeout: number | undefined,
  a: A,
  b: B,
  c: C,
): number {
  return startTimeout(() => handler(a, b, c), timeout);
}

export function setTimeout$6<Given, A, B, C, D>(
  handler: (a: A, b: B, c: C, d: D) => void,
  timeout: number | undefined,
  a: A,
  b: B,
  c: C,
  d: D,
): number {
  return startTimeout(() => handler(a, b, c, d), timeout);
}

function startInterval(callback: () => void, timeout: number | undefined): number {
  const id = timerNew();
  unattended(repeat(id, delayOf(timeout), callback));
  return id;
}

function startTimeout(callback: () => void, timeout: number | undefined): number {
  const id = timerNew();
  unattended(runOnce(id, delayOf(timeout), callback));
  return id;
}

function delayOf(timeout: number | undefined): number {
  const whole = integer(timeout ?? 1);
  return whole >= 1 && whole <= MAX_DELAY ? whole : 1;
}

async function runOnce(id: number, delay: number, callback: () => void): Promise<void> {
  await timerWait(id, delay);
  timerClear(id);
  callback();
}

async function repeat(id: number, delay: number, callback: () => void): Promise<void> {
  while (timerIsLive(id)) {
    await timerWait(id, delay);
    unattended(call(callback));
  }
}

/** What `callback` throws does not end the interval. */
async function call(callback: () => void): Promise<void> {
  callback();
}
