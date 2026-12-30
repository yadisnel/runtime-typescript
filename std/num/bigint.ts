// The helpers for `bigint` (022 FR-006).

import { divisionByZero, outOfBigint } from "./errors.ts";
import { wrapped } from "./native.ts";

const HEX = 16;
const BITS_OF_HEX = 4;
const BITS_OF_BYTE = 8;
const HEX_OF_BYTE = 2;

function magnitude(a: bigint): bigint {
  return a < 0n ? -a : a;
}

/** `a` modulo `mod`, from 0 up to the magnitude of `mod`. */
function reduced(a: bigint, mod: bigint): bigint {
  const rest = a % mod;
  return rest < 0n ? rest + mod : rest;
}

/**
 * `base` to the power of `exp`, modulo `mod`. Throws when `exp` is negative or `mod` is zero.
 * @example
 * ```ts
 * console.log(bigintModPow(3n, 4n, 5n)); // 1n
 * ```
 */
export function bigintModPow(base: bigint, exp: bigint, mod: bigint): bigint {
  if (mod === 0n) {
    throw divisionByZero();
  }
  if (exp < 0n) {
    throw outOfBigint("The exponent of bigintModPow is negative");
  }
  const modulus = magnitude(mod);
  const bits = exp.toString(2);
  const factor = reduced(base, modulus);
  let result = reduced(1n, modulus);
  for (let at = 0; at < bits.length; at++) {
    result = (result * result) % modulus;
    if (bits.charAt(at) === "1") {
      result = (result * factor) % modulus;
    }
  }
  return result;
}

/**
 * The greatest common divisor of two integers.
 * @example
 * ```ts
 * console.log(bigintGcd(12n, 18n)); // 6n
 * ```
 */
export function bigintGcd(a: bigint, b: bigint): bigint {
  let greater = magnitude(a);
  let less = magnitude(b);
  while (less !== 0n) {
    const rest = greater % less;
    greater = less;
    less = rest;
  }
  return greater;
}

/**
 * The whole part of the square root. Throws when `a` is negative.
 * @example
 * ```ts
 * console.log(bigintSqrt(17n)); // 4n
 * ```
 */
export function bigintSqrt(a: bigint): bigint {
  if (a < 0n) {
    throw outOfBigint("The square root of a negative bigint");
  }
  if (a === 0n) {
    return 0n;
  }
  // The first estimate is a power of two that is not below the root, so each step of Newton's method goes down to it.
  let root = 1n << BigInt(Math.ceil(lengthInBits(a) / 2));
  while (true) {
    const next = (root + a / root) >> 1n;
    if (next >= root) {
      return root;
    }
    root = next;
  }
}

function lengthInBits(a: bigint): number {
  const digits = magnitude(a).toString(HEX);
  const first = Number.parseInt(digits.charAt(0), HEX);
  return (digits.length - 1) * BITS_OF_HEX + (first === 0 ? 0 : 32 - Math.clz32(first));
}

/**
 * How many bits the value of `a` takes, without its sign.
 * @example
 * ```ts
 * console.log(bigintBitLength(255n)); // 8
 * ```
 */
export function bigintBitLength(a: bigint): i64 {
  return wrapped<number, i64>(lengthInBits(a));
}

/**
 * The fewest bytes that hold `a` in two's complement.
 * @example
 * ```ts
 * console.log(bigintToBytes(256n).length); // 2
 * ```
 */
export function bigintToBytes(a: bigint, order: "be" | "le" = "be"): Uint8Array {
  // The bits of the magnitude, or of `-a - 1` for a negative one, and the bit of the sign.
  const length = Math.floor(lengthInBits(a < 0n ? -a - 1n : a) / BITS_OF_BYTE) + 1;
  const bits = BigInt.asUintN(length * BITS_OF_BYTE, a);
  const bytes = Uint8Array.fromHex(bits.toString(HEX).padStart(length * HEX_OF_BYTE, "0"));
  return order === "le" ? bytes.reverse() : bytes;
}

/**
 * The integer of some bytes, the most significant first unless `order` is `le`.
 * @example
 * ```ts
 * console.log(bigintFromBytes(new Uint8Array([1, 0]))); // 256n
 * ```
 */
export function bigintFromBytes(b: Uint8Array, order: "be" | "le" = "be", signed = true): bigint {
  if (b.length === 0) {
    return 0n;
  }
  const bytes = order === "le" ? b.toReversed() : b;
  const value = BigInt(`0x${bytes.toHex()}`);
  return signed ? BigInt.asIntN(b.length * BITS_OF_BYTE, value) : value;
}
