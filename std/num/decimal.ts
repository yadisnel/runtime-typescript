// `decimal` (022 FR-004): a value of 28 digits with up to 28 of them after the point. Its arithmetic is in
// `crates/rt-abi/src/decimal_math.rs`.

import { err, ok, type Result } from "rt:result";

import { digitsText } from "../lang/intl.ts";
import {
  decimalAdd,
  decimalCompare,
  decimalDivide,
  decimalFromLong,
  decimalFromNumber,
  decimalMultiply,
  decimalNegate,
  decimalParse,
  decimalRemainder,
  decimalRound,
  decimalScale,
  decimalToLong,
  decimalToNumber,
  decimalToString,
  decimalWithScale,
  type Digits,
  wrapped,
} from "./native.ts";
import type { NumError } from "./types.ts";

/** Where a `Decimal` goes when it has more digits than those asked for. */
export type RoundingMode = "half-even" | "half-up" | "half-down" | "up" | "down" | "ceil" | "floor";

/** The number that the runtime has for a mode. */
function numberOf(mode: RoundingMode): i32 {
  switch (mode) {
    case "half-even":
      return 0;
    case "half-up":
      return 1;
    case "half-down":
      return 2;
    case "up":
      return 3;
    case "down":
      return 4;
    case "ceil":
      return 5;
    case "floor":
      return 6;
  }
}

/** The scale that tells `decimalDivide` to keep as many digits as fit. */
const AS_MANY_AS_FIT = -1;

function digitsOf(value: string | i64 | i32 | bigint): Digits {
  if (typeof value === "string") {
    return decimalParse(value);
  }
  return typeof value === "bigint"
    ? decimalParse(value.toString())
    : decimalFromLong(wrapped<i64 | i32, i64>(value));
}

function signOf(order: i32): -1 | 0 | 1 {
  if (order === 0) {
    return 0;
  }
  return order < 0 ? -1 : 1;
}

/**
 * A number in base ten, which keeps cents exact: use it for money.
 * @example
 * ```ts
 * const price = decimal.from("19.90");
 * const total = price.mul(decimal.from(3));
 * console.log(total.toString()); // 59.70
 * console.log(total.round(1).toString()); // 59.7
 * ```
 */
export class decimal {
  readonly #digits: Digits;

  static readonly ZERO: decimal = new decimal(decimalFromLong(0));
  static readonly ONE: decimal = new decimal(decimalFromLong(1));

  private constructor(digits: Digits) {
    this.#digits = digits;
  }

  static from(value: string | i64 | i32 | bigint, scale?: i32): decimal {
    const digits = digitsOf(value);
    return new decimal(scale === undefined ? digits : decimalWithScale(digits, scale));
  }

  static fromNumber(value: f64, scale: i32, mode: RoundingMode = "half-even"): decimal {
    return new decimal(decimalFromNumber(value, scale, numberOf(mode)));
  }

  static parse(s: string): decimal {
    return new decimal(decimalParse(s));
  }

  static tryParse(s: string): Result<decimal, NumError> {
    try {
      return ok(decimal.parse(s));
    } catch (error) {
      if (error instanceof SyntaxError || error instanceof RangeError) {
        return err(error);
      }
      throw error;
    }
  }

  get scale(): i32 {
    return decimalScale(this.#digits);
  }

  add(other: decimal): decimal {
    return new decimal(decimalAdd(this.#digits, other.#digits));
  }

  sub(other: decimal): decimal {
    return new decimal(decimalAdd(this.#digits, decimalNegate(other.#digits)));
  }

  mul(other: decimal): decimal {
    return new decimal(decimalMultiply(this.#digits, other.#digits));
  }

  div(other: decimal, scale?: i32, mode: RoundingMode = "half-even"): decimal {
    if (scale === undefined) {
      return new decimal(
        decimalDivide(this.#digits, other.#digits, AS_MANY_AS_FIT, numberOf(mode)),
      );
    }
    // A scale below 0 is wrong here, and `decimalWithScale` says so.
    const checked = scale < 0 ? decimalWithScale(this.#digits, scale) : this.#digits;
    return new decimal(decimalDivide(checked, other.#digits, scale, numberOf(mode)));
  }

  rem(other: decimal): decimal {
    return new decimal(decimalRemainder(this.#digits, other.#digits));
  }

  neg(): decimal {
    return new decimal(decimalNegate(this.#digits));
  }

  abs(): decimal {
    return this.sign() < 0 ? this.neg() : this;
  }

  round(scale: i32, mode: RoundingMode = "half-even"): decimal {
    return new decimal(decimalRound(this.#digits, scale, numberOf(mode)));
  }

  compare(other: decimal): -1 | 0 | 1 {
    return signOf(decimalCompare(this.#digits, other.#digits));
  }

  equals(other: decimal): boolean {
    return decimalCompare(this.#digits, other.#digits) === 0;
  }

  lt(other: decimal): boolean {
    return decimalCompare(this.#digits, other.#digits) < 0;
  }

  lte(other: decimal): boolean {
    return decimalCompare(this.#digits, other.#digits) <= 0;
  }

  gt(other: decimal): boolean {
    return decimalCompare(this.#digits, other.#digits) > 0;
  }

  gte(other: decimal): boolean {
    return decimalCompare(this.#digits, other.#digits) >= 0;
  }

  isZero(): boolean {
    return this.sign() === 0;
  }

  sign(): -1 | 0 | 1 {
    return this.compare(decimal.ZERO);
  }

  toFixed(scale: i32, mode: RoundingMode = "half-even"): string {
    const rounded = this.round(scale, mode);
    const text = rounded.toString();
    const missing = scale - rounded.scale;
    if (missing <= 0) {
      return text;
    }
    return `${text}${rounded.scale === 0 ? "." : ""}${"0".repeat(missing)}`;
  }

  toString(): string {
    return decimalToString(this.#digits);
  }

  toJSON(): string {
    return decimalToString(this.#digits);
  }

  format(locale: string, options?: Intl.NumberFormatOptions): string {
    return digitsText(decimalToString(this.#digits), locale, options);
  }

  toNumber(): f64 {
    return decimalToNumber(this.#digits);
  }

  toI64(mode: RoundingMode = "half-even"): i64 {
    return decimalToLong(this.#digits, numberOf(mode));
  }
}
