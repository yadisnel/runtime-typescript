// The conversions and the operations on integers of `rt:num` in the browser, where an integer of 64 bits is a `bigint` and
// any other a `number`. The value does not say its type, so `crates/rtc-client` gives the name of the type to each
// operation: `idiv(a, b)` is `idiv("i32")(a, b)` there. The results and the errors are those of `std/num/`.

import { divisionByZero, notFinite, notNumber, outOfRange } from "../../num/errors.ts";
import { hasExponent, holdsNumber, isInteger } from "../../num/parse.ts";
import { single } from "../../num/single.ts";
import { err, ok, type Result } from "../../result/mod.ts";
import { isDevelopment } from "./dom.ts";
import { integerIn, wholeOf } from "./num_values.ts";
import { fits } from "./ops.ts";

type Kind = "i32" | "i64" | "u8" | "u32" | "u64";
type Integer = number | bigint;
type Source = number | bigint | string;
type NumError = SyntaxError | RangeError;
type Pair<T> = (a: Integer, b: Integer) => T;

const TEN = 10;
const BITS_OF_BYTE = 8;
const BYTE = 0xffn;

function bitsOf(kind: Kind): number {
  switch (kind) {
    case "u8":
      return 8;
    case "i32":
    case "u32":
      return 32;
    case "i64":
    case "u64":
      return 64;
  }
}

function isSigned(kind: Kind): boolean {
  return kind === "i32" || kind === "i64";
}

function least(kind: Kind): bigint {
  return isSigned(kind) ? -(1n << BigInt(bitsOf(kind) - 1)) : 0n;
}

function greatest(kind: Kind): bigint {
  return (1n << BigInt(isSigned(kind) ? bitsOf(kind) - 1 : bitsOf(kind))) - 1n;
}

/** `value`, which the type holds, as the browser has it. */
function kept(kind: Kind, value: bigint): Integer {
  return bitsOf(kind) === 64 ? value : Number(value);
}

function heldOrNull(kind: Kind, value: bigint): Integer | null {
  return value < least(kind) || value > greatest(kind) ? null : kept(kind, value);
}

/** The low bits of `value`. */
function low(kind: Kind, value: bigint): Integer {
  const bits = bitsOf(kind);
  return kept(kind, isSigned(kind) ? BigInt.asIntN(bits, value) : BigInt.asUintN(bits, value));
}

/** The bits of `value`, without a sign. */
function unsigned(kind: Kind, value: Integer): bigint {
  return BigInt.asUintN(bitsOf(kind), BigInt(value));
}

function fromText(kind: Kind, text: string): Integer {
  if (!holdsNumber(text)) {
    throw notNumber(text, kind);
  }
  // Without an exponent, the digits before the point are the value, however many they are.
  const point = text.indexOf(".");
  const whole = point < 0 ? text : text.slice(0, point);
  if (!isInteger(whole, TEN) || hasExponent(text)) {
    return converted(kind, Number(text));
  }
  const value = integerIn(whole, TEN);
  const held = value === null ? null : heldOrNull(kind, value);
  if (held === null) {
    throw outOfRange(text, kind);
  }
  return held;
}

function converted(kind: Kind, value: Source): Integer {
  if (typeof value === "string") {
    return fromText(kind, value);
  }
  if (typeof value === "number" && !Number.isFinite(value)) {
    throw notFinite(value, kind);
  }
  const held = heldOrNull(kind, wholeOf(value));
  if (held === null) {
    throw outOfRange(`${value}`, kind);
  }
  return held;
}

function wrapping(kind: Kind, value: Integer): Integer {
  return low(kind, wholeOf(value));
}

function saturating(kind: Kind, value: Integer): Integer {
  if (value === Infinity) {
    return kept(kind, greatest(kind));
  }
  if (value === -Infinity) {
    return kept(kind, least(kind));
  }
  const whole = wholeOf(value);
  return heldOrNull(kind, whole) ?? kept(kind, whole < 0n ? least(kind) : greatest(kind));
}

function parsed(kind: Kind, text: string, radix: number): Integer | NumError {
  const value = integerIn(text, radix);
  const held = value === null ? null : heldOrNull(kind, value);
  if (held !== null) {
    return held;
  }
  return isInteger(text, radix) ? outOfRange(text, kind) : notNumber(text, kind);
}

function parse(kind: Kind, text: string, radix: number): Integer {
  const value = parsed(kind, text, radix);
  if (value instanceof Error) {
    throw value;
  }
  return value;
}

function tryParse(kind: Kind, text: string, radix: number): Result<Integer, NumError> {
  const value = parsed(kind, text, radix);
  return value instanceof Error ? err(value) : ok(value);
}

export function i32(value: Source): Integer {
  return converted("i32", value);
}
i32.MIN = -2_147_483_648;
i32.MAX = 2_147_483_647;
i32.wrapping = (value: Integer): Integer => wrapping("i32", value);
i32.saturating = (value: Integer): Integer => saturating("i32", value);
i32.parse = (s: string, radix: number = TEN): Integer => parse("i32", s, radix);
i32.tryParse = (s: string, radix: number = TEN): Result<Integer, NumError> =>
  tryParse("i32", s, radix);

export function i64(value: Source): Integer {
  return converted("i64", value);
}
i64.MIN = -9_223_372_036_854_775_808n;
i64.MAX = 9_223_372_036_854_775_807n;
i64.wrapping = (value: Integer): Integer => wrapping("i64", value);
i64.saturating = (value: Integer): Integer => saturating("i64", value);
i64.parse = (s: string, radix: number = TEN): Integer => parse("i64", s, radix);
i64.tryParse = (s: string, radix: number = TEN): Result<Integer, NumError> =>
  tryParse("i64", s, radix);

export function u8(value: Source): Integer {
  return converted("u8", value);
}
u8.MIN = 0;
u8.MAX = 255;
u8.wrapping = (value: Integer): Integer => wrapping("u8", value);
u8.saturating = (value: Integer): Integer => saturating("u8", value);
u8.parse = (s: string, radix: number = TEN): Integer => parse("u8", s, radix);
u8.tryParse = (s: string, radix: number = TEN): Result<Integer, NumError> =>
  tryParse("u8", s, radix);

export function u32(value: Source): Integer {
  return converted("u32", value);
}
u32.MIN = 0;
u32.MAX = 4_294_967_295;
u32.wrapping = (value: Integer): Integer => wrapping("u32", value);
u32.saturating = (value: Integer): Integer => saturating("u32", value);
u32.parse = (s: string, radix: number = TEN): Integer => parse("u32", s, radix);
u32.tryParse = (s: string, radix: number = TEN): Result<Integer, NumError> =>
  tryParse("u32", s, radix);

export function u64(value: Source): Integer {
  return converted("u64", value);
}
u64.MIN = 0n;
u64.MAX = 18_446_744_073_709_551_615n;
u64.wrapping = (value: Integer): Integer => wrapping("u64", value);
u64.saturating = (value: Integer): Integer => saturating("u64", value);
u64.parse = (s: string, radix: number = TEN): Integer => parse("u64", s, radix);
u64.tryParse = (s: string, radix: number = TEN): Result<Integer, NumError> =>
  tryParse("u64", s, radix);

export function f32(value: Source): number {
  return typeof value === "bigint" ? single(value) : Math.fround(Number(value));
}

export function f64(value: Source): number {
  return Number(value);
}

/** The division rounded towards zero, whose result does not fit only for the least integer by -1. */
function quotient(kind: Kind, a: Integer, b: Integer): Integer {
  if (BigInt(b) === 0n) {
    throw divisionByZero();
  }
  const exact = BigInt(a) / BigInt(b);
  return isDevelopment ? kept(kind, fits(exact, least(kind), greatest(kind))) : low(kind, exact);
}

function remainder(a: Integer, b: Integer): bigint {
  if (BigInt(b) === 0n) {
    throw divisionByZero();
  }
  return BigInt(a) % BigInt(b);
}

export function idiv(kind: Kind): Pair<Integer> {
  return (a, b) => quotient(kind, a, b);
}

export function irem(kind: Kind): Pair<Integer> {
  return (a, b) => kept(kind, remainder(a, b));
}

export function imod(kind: Kind): Pair<Integer> {
  return (a, b) => {
    const rest = remainder(a, b);
    if (rest >= 0n) {
      return kept(kind, rest);
    }
    return low(kind, b < 0 ? rest - BigInt(b) : rest + BigInt(b));
  };
}

export function checkedAdd(kind: Kind): Pair<Integer | null> {
  return (a, b) => heldOrNull(kind, BigInt(a) + BigInt(b));
}

export function checkedSub(kind: Kind): Pair<Integer | null> {
  return (a, b) => heldOrNull(kind, BigInt(a) - BigInt(b));
}

export function checkedMul(kind: Kind): Pair<Integer | null> {
  return (a, b) => heldOrNull(kind, BigInt(a) * BigInt(b));
}

export function wrappingAdd(kind: Kind): Pair<Integer> {
  return (a, b) => low(kind, BigInt(a) + BigInt(b));
}

export function wrappingSub(kind: Kind): Pair<Integer> {
  return (a, b) => low(kind, BigInt(a) - BigInt(b));
}

export function wrappingMul(kind: Kind): Pair<Integer> {
  return (a, b) => low(kind, BigInt(a) * BigInt(b));
}

export function saturatingAdd(kind: Kind): Pair<Integer> {
  return (a, b) => saturating(kind, BigInt(a) + BigInt(b));
}

export function saturatingSub(kind: Kind): Pair<Integer> {
  return (a, b) => saturating(kind, BigInt(a) - BigInt(b));
}

export function saturatingMul(kind: Kind): Pair<Integer> {
  return (a, b) => saturating(kind, BigInt(a) * BigInt(b));
}

export function popcount(kind: Kind): (a: Integer) => number {
  return (a) => unsigned(kind, a).toString(2).replaceAll("0", "").length;
}

export function leadingZeros(kind: Kind): (a: Integer) => number {
  return (a) => {
    const bits = unsigned(kind, a);
    return bitsOf(kind) - (bits === 0n ? 0 : bits.toString(2).length);
  };
}

export function trailingZeros(kind: Kind): (a: Integer) => number {
  return (a) => {
    const bits = unsigned(kind, a);
    const digits = bits.toString(2);
    return bits === 0n ? bitsOf(kind) : digits.length - 1 - digits.lastIndexOf("1");
  };
}

/** The bits moved `count` places up, those that fall off brought in below. */
function rotated(kind: Kind, a: Integer, count: number): Integer {
  const width = bitsOf(kind);
  const by = ((count % width) + width) % width;
  const bits = unsigned(kind, a);
  return low(kind, bits << BigInt(by) | bits >> BigInt(width - by));
}

export function rotateLeft(kind: Kind): (a: Integer, n: number) => Integer {
  return (a, n) => rotated(kind, a, n);
}

export function rotateRight(kind: Kind): (a: Integer, n: number) => Integer {
  return (a, n) => rotated(kind, a, -n);
}

export function byteSwap(kind: Kind): (a: Integer) => Integer {
  return (a) => {
    let left = unsigned(kind, a);
    let swapped = 0n;
    for (let at = 0; at < bitsOf(kind); at += BITS_OF_BYTE) {
      swapped = swapped << BigInt(BITS_OF_BYTE) | left & BYTE;
      left >>= BigInt(BITS_OF_BYTE);
    }
    return low(kind, swapped);
  };
}

export function isPowerOfTwo(kind: Kind): (a: Integer) => boolean {
  return (a) => a > 0 && popcount(kind)(a) === 1;
}

export function abs(kind: Kind): (a: Integer) => Integer {
  return (a) => a < 0 ? quotient(kind, a, -1) : a;
}

/** The comparisons of JavaScript are those of every type, so this one asks for none. */
export function clamp(v: Integer, lo: Integer, hi: Integer): Integer {
  const above = v < lo ? lo : v;
  return above > hi ? hi : above;
}
