// The exports of `rt:num` as its contracts declare them, for the programs of the suites until `std/num` exists.

import type { Result } from "rt:result";

export declare function idiv<T extends IntType>(a: T, b: T): T;

export declare function irem<T extends IntType>(a: T, b: T): T;

export declare function imod<T extends IntType>(a: T, b: T): T;

export declare function checkedAdd<T extends IntType>(a: T, b: T): T | null;

export declare function checkedSub<T extends IntType>(a: T, b: T): T | null;

export declare function checkedMul<T extends IntType>(a: T, b: T): T | null;

export declare function wrappingAdd<T extends IntType>(a: T, b: T): T;

export declare function wrappingSub<T extends IntType>(a: T, b: T): T;

export declare function wrappingMul<T extends IntType>(a: T, b: T): T;

export declare function saturatingAdd<T extends IntType>(a: T, b: T): T;

export declare function saturatingSub<T extends IntType>(a: T, b: T): T;

export declare function saturatingMul<T extends IntType>(a: T, b: T): T;

export declare function popcount<T extends IntType>(a: T): i32;

export declare function leadingZeros<T extends IntType>(a: T): i32;

export declare function trailingZeros<T extends IntType>(a: T): i32;

export declare function rotateLeft<T extends IntType>(a: T, n: i32): T;

export declare function rotateRight<T extends IntType>(a: T, n: i32): T;

export declare function byteSwap<T extends IntType>(a: T): T;

export declare function isPowerOfTwo<T extends IntType>(a: T): boolean;

export declare function abs<T extends IntType>(a: T): T;

export declare function clamp<T extends NumType>(v: T, lo: T, hi: T): T;

export declare function bigintModPow(base: bigint, exp: bigint, mod: bigint): bigint;

export declare function bigintGcd(a: bigint, b: bigint): bigint;

export declare function bigintSqrt(a: bigint): bigint;

export declare function bigintBitLength(a: bigint): i64;

export declare function bigintToBytes(a: bigint, order?: "be" | "le"): Uint8Array;

export declare function bigintFromBytes(b: Uint8Array, order?: "be" | "le", signed?: boolean): bigint;

export declare class decimal {
  private constructor();
  static from(value: string | i64 | i32 | bigint, scale?: i32): decimal;
  static fromNumber(value: f64, scale: i32, mode?: RoundingMode): decimal;
  static parse(s: string): decimal;
  static tryParse(s: string): Result<decimal, NumError>;
  static readonly ZERO: decimal;
  static readonly ONE: decimal;
  add(other: decimal): decimal;
  sub(other: decimal): decimal;
  mul(other: decimal): decimal;
  div(other: decimal, scale?: i32, mode?: RoundingMode): decimal;
  rem(other: decimal): decimal;
  neg(): decimal;
  abs(): decimal;
  round(scale: i32, mode?: RoundingMode): decimal;
  compare(other: decimal): -1 | 0 | 1;
  equals(other: decimal): boolean;
  lt(other: decimal): boolean;
  lte(other: decimal): boolean;
  gt(other: decimal): boolean;
  gte(other: decimal): boolean;
  isZero(): boolean;
  sign(): -1 | 0 | 1;
  readonly scale: i32;
  toFixed(scale: i32, mode?: RoundingMode): string;
  toString(): string;
  toJSON(): string;
  toNumber(): f64;
  toI64(mode?: RoundingMode): i64;
  format(locale: string, options?: Intl.NumberFormatOptions): string;
}

export declare const i32: {
  (value: number | bigint | string): i32;
  wrapping(value: number | bigint): i32;
  saturating(value: number | bigint): i32;
  readonly MIN: i32;
  readonly MAX: i32;
  parse(s: string, radix?: i32): i32;
  tryParse(s: string, radix?: i32): Result<i32, NumError>;
};

export declare const i64: {
  (value: number | bigint | string): i64;
  wrapping(value: number | bigint): i64;
  saturating(value: number | bigint): i64;
  readonly MIN: i64;
  readonly MAX: i64;
  parse(s: string, radix?: i32): i64;
  tryParse(s: string, radix?: i32): Result<i64, NumError>;
};

export declare const u8: {
  (value: number | bigint | string): u8;
  wrapping(value: number | bigint): u8;
  saturating(value: number | bigint): u8;
  readonly MIN: u8;
  readonly MAX: u8;
  parse(s: string, radix?: i32): u8;
  tryParse(s: string, radix?: i32): Result<u8, NumError>;
};

export declare const u32: {
  (value: number | bigint | string): u32;
  wrapping(value: number | bigint): u32;
  saturating(value: number | bigint): u32;
  readonly MIN: u32;
  readonly MAX: u32;
  parse(s: string, radix?: i32): u32;
  tryParse(s: string, radix?: i32): Result<u32, NumError>;
};

export declare const u64: {
  (value: number | bigint | string): u64;
  wrapping(value: number | bigint): u64;
  saturating(value: number | bigint): u64;
  readonly MIN: u64;
  readonly MAX: u64;
  parse(s: string, radix?: i32): u64;
  tryParse(s: string, radix?: i32): Result<u64, NumError>;
};

export declare const f32: {
  (value: number | bigint | string): f32;
};

export declare const f64: {
  (value: number | bigint | string): f64;
};

// What the contracts name and do not declare.

export type IntType = i32 | i64 | u8 | u32 | u64;
export type NumType = IntType | f32 | f64;
export type RoundingMode = "ceil" | "floor" | "expand" | "trunc" | "halfCeil" | "halfExpand" | "halfEven";
export interface NumError extends Error { readonly code: string }
