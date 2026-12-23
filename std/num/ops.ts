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

export function idiv<T extends IntType>(a: T, b: T): T {
  return quotientOf<T>(a, b);
}

export function irem<T extends IntType>(a: T, b: T): T {
  return remainderOf<T>(a, b);
}

export function imod<T extends IntType>(a: T, b: T): T {
  const rest = remainderOf<T>(a, b);
  if (rest >= 0) {
    return rest;
  }
  return b < 0 ? subWrapping<T>(rest, b) : addWrapping<T>(rest, b);
}

export function checkedAdd<T extends IntType>(a: T, b: T): T | null {
  return addOrNull<T>(a, b);
}

export function checkedSub<T extends IntType>(a: T, b: T): T | null {
  return subOrNull<T>(a, b);
}

export function checkedMul<T extends IntType>(a: T, b: T): T | null {
  return mulOrNull<T>(a, b);
}

export function wrappingAdd<T extends IntType>(a: T, b: T): T {
  return addWrapping<T>(a, b);
}

export function wrappingSub<T extends IntType>(a: T, b: T): T {
  return subWrapping<T>(a, b);
}

export function wrappingMul<T extends IntType>(a: T, b: T): T {
  return mulWrapping<T>(a, b);
}

export function saturatingAdd<T extends IntType>(a: T, b: T): T {
  return addOrNull<T>(a, b) ?? (b < 0 ? leastOf<T>() : greatestOf<T>());
}

export function saturatingSub<T extends IntType>(a: T, b: T): T {
  // Without a sign, only a result below 0 is outside.
  const isAbove = b < 0;
  return subOrNull<T>(a, b) ?? (isAbove ? greatestOf<T>() : leastOf<T>());
}

export function saturatingMul<T extends IntType>(a: T, b: T): T {
  return mulOrNull<T>(a, b) ?? (a < 0 === b < 0 ? greatestOf<T>() : leastOf<T>());
}

export function popcount<T extends IntType>(a: T): i32 {
  return onesOf<T>(a);
}

export function leadingZeros<T extends IntType>(a: T): i32 {
  return zerosBefore<T>(a);
}

export function trailingZeros<T extends IntType>(a: T): i32 {
  return zerosAfter<T>(a);
}

export function rotateLeft<T extends IntType>(a: T, n: i32): T {
  return rotated<T>(a, n);
}

export function rotateRight<T extends IntType>(a: T, n: i32): T {
  return rotated<T>(a, subWrapping<i32>(0, n));
}

export function byteSwap<T extends IntType>(a: T): T {
  return bytesReversed<T>(a);
}

export function isPowerOfTwo<T extends IntType>(a: T): boolean {
  return a > 0 && onesOf<T>(a) === 1;
}

export function abs<T extends IntType>(a: T): T {
  // The division by -1 is the only one that overflows, and it does where the negation does.
  return a < 0 ? quotientOf<T>(a, wrapped<i32, T>(-1)) : a;
}

export function clamp<T extends NumType>(v: T, lo: T, hi: T): T {
  const above = v < lo ? lo : v;
  return above > hi ? hi : above;
}
