// The conversions to each type of number.

import { type Result, err, ok } from "rt:result";

import { notFinite, notNumber, outOfRange } from "./errors.ts";
import { bigintLow, fitting, greatestOf, leastOf, nearest, wrapped } from "./native.ts";
import { hasExponent, holdsNumber, integerOf, isInteger, parsed } from "./parse.ts";
import { single } from "./single.ts";
import type { IntSource, IntType, NumError, NumSource } from "./types.ts";

const TEN = 10;

type Plain = number | i64 | u64;

function fromBigint<T extends IntType>(value: bigint): T | null {
  const low = wrapped<i64, T>(bigintLow(value));
  return low < value || low > value ? null : low;
}

/** Why no `type` is the whole part of `value`. */
function unfit(value: Plain, type: string): RangeError {
  const number = nearest<Plain, f64>(value);
  return Number.isFinite(number) ? outOfRange(`${value}`, type) : notFinite(number, type);
}

function fromPlain<T extends IntType>(value: Plain, type: string): T {
  const whole = fitting<Plain, T>(value);
  if (whole === null) {
    throw unfit(value, type);
  }
  return whole;
}

/** The integer that a text in decimal is, without its fraction. */
function fromText<T extends IntType>(text: string, type: string): T {
  if (!holdsNumber(text)) {
    throw notNumber(text, type);
  }
  // Without an exponent, the digits before the point are the value, however many they are.
  const point = text.indexOf(".");
  const whole = point < 0 ? text : text.slice(0, point);
  if (!isInteger(whole, TEN) || hasExponent(text)) {
    return fromPlain<T>(Number(text), type);
  }
  const value = integerOf<T>(whole, TEN);
  if (value === null) {
    throw outOfRange(text, type);
  }
  return value;
}

function converted<T extends IntType>(value: NumSource, type: string): T {
  if (typeof value === "string") {
    return fromText<T>(value, type);
  }
  if (typeof value !== "bigint") {
    return fromPlain<T>(value, type);
  }
  const whole = fromBigint<T>(value);
  if (whole === null) {
    throw outOfRange(`${value}`, type);
  }
  return whole;
}

function wrapping<T extends IntType>(value: IntSource): T {
  return typeof value === "bigint" ? wrapped<i64, T>(bigintLow(value)) : wrapped<Plain, T>(value);
}

function saturating<T extends IntType>(value: IntSource): T {
  if (typeof value === "bigint") {
    return fromBigint<T>(value) ?? (value < 0n ? leastOf<T>() : greatestOf<T>());
  }
  const whole = fitting<Plain, T>(value);
  if (whole !== null) {
    return whole;
  }
  const number = nearest<Plain, f64>(value);
  if (Number.isNaN(number)) {
    return wrapped<i32, T>(0);
  }
  return number < 0 ? leastOf<T>() : greatestOf<T>();
}

function parse<T extends IntType>(text: string, radix: i32, type: string): T {
  const value = parsed<T>(text, radix, type);
  if (value instanceof Error) {
    throw value;
  }
  return value;
}

function tryParse<T extends IntType>(text: string, radix: i32, type: string): Result<T, NumError> {
  const value = parsed<T>(text, radix, type);
  return value instanceof Error ? err(value) : ok(value);
}

const I32_MIN: i32 = -2_147_483_648;
const I32_MAX: i32 = 2_147_483_647;

/**
 * The whole part of a value as a signed integer of 32 bits. Throws a `RangeError` when it does not fit.
 * @example
 * ```ts
 * const page: i32 = i32(7.9);
 * console.log(page); // 7
 * console.log(i32.parse("42")); // 42
 * ```
 */
export function i32(value: NumSource): i32 {
  return converted<i32>(value, "i32");
}
i32.MIN = I32_MIN;
i32.MAX = I32_MAX;
i32.wrapping = (value: IntSource): i32 => wrapping<i32>(value);
i32.saturating = (value: IntSource): i32 => saturating<i32>(value);
i32.parse = (s: string, radix: i32 = TEN): i32 => parse<i32>(s, radix, "i32");
i32.tryParse = (s: string, radix: i32 = TEN): Result<i32, NumError> =>
  tryParse<i32>(s, radix, "i32");

const I64_MIN: i64 = -9_223_372_036_854_775_808;
const I64_MAX: i64 = 9_223_372_036_854_775_807;

/**
 * The whole part of a value as a signed integer of 64 bits. Throws a `RangeError` when it does not fit.
 * @example
 * ```ts
 * const size: i64 = i64(1_099_511_627_776);
 * console.log(size / 1024); // 1073741824
 * ```
 */
export function i64(value: NumSource): i64 {
  return converted<i64>(value, "i64");
}
i64.MIN = I64_MIN;
i64.MAX = I64_MAX;
i64.wrapping = (value: IntSource): i64 => wrapping<i64>(value);
i64.saturating = (value: IntSource): i64 => saturating<i64>(value);
i64.parse = (s: string, radix: i32 = TEN): i64 => parse<i64>(s, radix, "i64");
i64.tryParse = (s: string, radix: i32 = TEN): Result<i64, NumError> =>
  tryParse<i64>(s, radix, "i64");

const U8_MIN: u8 = 0;
const U8_MAX: u8 = 255;

/**
 * The whole part of a value as an integer from 0 to 255. Throws a `RangeError` when it does not fit.
 * @example
 * ```ts
 * const byte: u8 = u8(255);
 * console.log(byte); // 255
 * console.log(u8.wrapping(256)); // 0
 * ```
 */
export function u8(value: NumSource): u8 {
  return converted<u8>(value, "u8");
}
u8.MIN = U8_MIN;
u8.MAX = U8_MAX;
u8.wrapping = (value: IntSource): u8 => wrapping<u8>(value);
u8.saturating = (value: IntSource): u8 => saturating<u8>(value);
u8.parse = (s: string, radix: i32 = TEN): u8 => parse<u8>(s, radix, "u8");
u8.tryParse = (s: string, radix: i32 = TEN): Result<u8, NumError> => tryParse<u8>(s, radix, "u8");

const U32_MIN: u32 = 0;
const U32_MAX: u32 = 4_294_967_295;

/**
 * The whole part of a value as an unsigned integer of 32 bits. Throws a `RangeError` when it does not fit.
 * @example
 * ```ts
 * console.log(u32(7)); // 7
 * console.log(u32.MAX); // 4294967295
 * ```
 */
export function u32(value: NumSource): u32 {
  return converted<u32>(value, "u32");
}
u32.MIN = U32_MIN;
u32.MAX = U32_MAX;
u32.wrapping = (value: IntSource): u32 => wrapping<u32>(value);
u32.saturating = (value: IntSource): u32 => saturating<u32>(value);
u32.parse = (s: string, radix: i32 = TEN): u32 => parse<u32>(s, radix, "u32");
u32.tryParse = (s: string, radix: i32 = TEN): Result<u32, NumError> =>
  tryParse<u32>(s, radix, "u32");

const U64_MIN: u64 = 0;
const U64_MAX: u64 = 18_446_744_073_709_551_615;

/**
 * The whole part of a value as an unsigned integer of 64 bits. Throws a `RangeError` when it does not fit.
 * @example
 * ```ts
 * console.log(u64(7)); // 7
 * console.log(u64.MIN); // 0
 * ```
 */
export function u64(value: NumSource): u64 {
  return converted<u64>(value, "u64");
}
u64.MIN = U64_MIN;
u64.MAX = U64_MAX;
u64.wrapping = (value: IntSource): u64 => wrapping<u64>(value);
u64.saturating = (value: IntSource): u64 => saturating<u64>(value);
u64.parse = (s: string, radix: i32 = TEN): u64 => parse<u64>(s, radix, "u64");
u64.tryParse = (s: string, radix: i32 = TEN): Result<u64, NumError> =>
  tryParse<u64>(s, radix, "u64");

/** The number that a text or a `bigint` is, by the rules of `Number`. */
function float(value: NumSource): Plain {
  return typeof value === "string" || typeof value === "bigint" ? Number(value) : value;
}

/**
 * The nearest number of 32 bits.
 * @example
 * ```ts
 * const half: f32 = f32(0.5);
 * console.log(half * f32(4)); // 2
 * ```
 */
export function f32(value: NumSource): f32 {
  return nearest<Plain, f32>(typeof value === "bigint" ? single(value) : float(value));
}

/**
 * The nearest number of 64 bits, the type of `number`.
 * @example
 * ```ts
 * const count: i64 = 3;
 * console.log(f64(count) / 2); // 1.5
 * ```
 */
export function f64(value: NumSource): f64 {
  return nearest<Plain, f64>(float(value));
}
