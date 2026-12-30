// The operations on the integers of each type (022 FR-003). Each is compiled for the type it is called with.

import {
  addOrNull,
  addWrapping,
  bytesReversed,
  greatestOf,
  leastOf,
  mulOrNull,
  mulWrapping,
  onesOf,
  quotientOf,
  remainderOf,
  rotated,
  subOrNull,
  subWrapping,
  wrapped,
  zerosAfter,
  zerosBefore,
} from "./native.ts";
import type { IntType, NumType } from "./types.ts";

/**
 * The whole part of a division, cut towards zero.
 * @example
 * ```ts
 * console.log(idiv(i32(-7), i32(2))); // -3
 * ```
 */
export function idiv<T extends IntType>(a: T, b: T): T {
  return quotientOf<T>(a, b);
}

/**
 * The remainder of `idiv`, with the sign of `a`, as `%` gives.
 * @example
 * ```ts
 * console.log(irem(i32(-7), i32(2))); // -1
 * ```
 */
export function irem<T extends IntType>(a: T, b: T): T {
  return remainderOf<T>(a, b);
}

/**
 * The remainder that is never negative, whatever the signs of `a` and `b`.
 * @example
 * ```ts
 * console.log(imod(i32(-7), i32(2))); // 1
 * ```
 */
export function imod<T extends IntType>(a: T, b: T): T {
  const rest = remainderOf<T>(a, b);
  if (rest >= 0) {
    return rest;
  }
  return b < 0 ? subWrapping<T>(rest, b) : addWrapping<T>(rest, b);
}

/**
 * The sum, or `null` when it does not fit in the type.
 * @example
 * ```ts
 * console.log(checkedAdd(i32(1), i32(2))); // 3
 * console.log(checkedAdd(i32.MAX, i32(1))); // null
 * ```
 */
export function checkedAdd<T extends IntType>(a: T, b: T): T | null {
  return addOrNull<T>(a, b);
}

/**
 * The difference, or `null` when it does not fit in the type.
 * @example
 * ```ts
 * console.log(checkedSub(i32(5), i32(2))); // 3
 * console.log(checkedSub(i32.MIN, i32(1))); // null
 * ```
 */
export function checkedSub<T extends IntType>(a: T, b: T): T | null {
  return subOrNull<T>(a, b);
}

/**
 * The product, or `null` when it does not fit in the type.
 * @example
 * ```ts
 * console.log(checkedMul(i32(3), i32(4))); // 12
 * console.log(checkedMul(i32.MAX, i32(2))); // null
 * ```
 */
export function checkedMul<T extends IntType>(a: T, b: T): T | null {
  return mulOrNull<T>(a, b);
}

/**
 * The sum, which starts again at the other limit of the type when it does not fit.
 * @example
 * ```ts
 * console.log(wrappingAdd(i32.MAX, i32(1)) === i32.MIN); // true
 * ```
 */
export function wrappingAdd<T extends IntType>(a: T, b: T): T {
  return addWrapping<T>(a, b);
}

/**
 * The difference, which starts again at the other limit of the type when it does not fit.
 * @example
 * ```ts
 * console.log(wrappingSub(i32.MIN, i32(1)) === i32.MAX); // true
 * ```
 */
export function wrappingSub<T extends IntType>(a: T, b: T): T {
  return subWrapping<T>(a, b);
}

/**
 * The low bits of the product, those that fit in the type.
 * @example
 * ```ts
 * console.log(wrappingMul(i32.MAX, i32(2))); // -2
 * ```
 */
export function wrappingMul<T extends IntType>(a: T, b: T): T {
  return mulWrapping<T>(a, b);
}

/**
 * The sum, or the limit of the type that it goes over.
 * @example
 * ```ts
 * console.log(saturatingAdd(i32.MAX, i32(1)) === i32.MAX); // true
 * ```
 */
export function saturatingAdd<T extends IntType>(a: T, b: T): T {
  return addOrNull<T>(a, b) ?? (b < 0 ? leastOf<T>() : greatestOf<T>());
}

/**
 * The difference, or the limit of the type that it goes over.
 * @example
 * ```ts
 * console.log(saturatingSub(i32.MIN, i32(1)) === i32.MIN); // true
 * ```
 */
export function saturatingSub<T extends IntType>(a: T, b: T): T {
  // Without a sign, only a result below 0 is outside.
  const isAbove = b < 0;
  return subOrNull<T>(a, b) ?? (isAbove ? greatestOf<T>() : leastOf<T>());
}

/**
 * The product, or the limit of the type that it goes over.
 * @example
 * ```ts
 * console.log(saturatingMul(i32.MAX, i32(2)) === i32.MAX); // true
 * ```
 */
export function saturatingMul<T extends IntType>(a: T, b: T): T {
  return mulOrNull<T>(a, b) ?? (a < 0 === b < 0 ? greatestOf<T>() : leastOf<T>());
}

/**
 * How many bits are one.
 * @example
 * ```ts
 * console.log(popcount(i32(7))); // 3
 * ```
 */
export function popcount<T extends IntType>(a: T): i32 {
  return onesOf<T>(a);
}

/**
 * How many bits are zero before the first one, from the most significant.
 * @example
 * ```ts
 * console.log(leadingZeros(i32(1))); // 31
 * ```
 */
export function leadingZeros<T extends IntType>(a: T): i32 {
  return zerosBefore<T>(a);
}

/**
 * How many bits are zero after the last one, down to the least significant.
 * @example
 * ```ts
 * console.log(trailingZeros(i32(8))); // 3
 * ```
 */
export function trailingZeros<T extends IntType>(a: T): i32 {
  return zerosAfter<T>(a);
}

/**
 * The bits moved `n` places to the left; those that leave come in on the right.
 * @example
 * ```ts
 * console.log(rotateLeft(u32(1), 4)); // 16
 * ```
 */
export function rotateLeft<T extends IntType>(a: T, n: i32): T {
  return rotated<T>(a, n);
}

/**
 * The bits moved `n` places to the right; those that leave come in on the left.
 * @example
 * ```ts
 * console.log(rotateRight(u32(16), 4)); // 1
 * ```
 */
export function rotateRight<T extends IntType>(a: T, n: i32): T {
  return rotated<T>(a, subWrapping<i32>(0, n));
}

/**
 * The integer with its bytes in the opposite order.
 * @example
 * ```ts
 * console.log(byteSwap(u32(1))); // 16777216
 * ```
 */
export function byteSwap<T extends IntType>(a: T): T {
  return bytesReversed<T>(a);
}

/**
 * Whether an integer is 1, 2, 4, 8 and so on.
 * @example
 * ```ts
 * console.log(isPowerOfTwo(i32(64))); // true
 * ```
 */
export function isPowerOfTwo<T extends IntType>(a: T): boolean {
  return a > 0 && onesOf<T>(a) === 1;
}

/**
 * The integer without its sign.
 * @example
 * ```ts
 * console.log(abs(i32(-3))); // 3
 * ```
 */
export function abs<T extends IntType>(a: T): T {
  // The division by -1 is the only one that overflows, and it does where the negation does.
  return a < 0 ? quotientOf<T>(a, wrapped<i32, T>(-1)) : a;
}

/**
 * `v`, or the nearest of `lo` and `hi` when it is outside them.
 * @example
 * ```ts
 * console.log(clamp(i32(12), i32(0), i32(10))); // 10
 * ```
 */
export function clamp<T extends NumType>(v: T, lo: T, hi: T): T {
  const above = v < lo ? lo : v;
  return above > hi ? hi : above;
}
