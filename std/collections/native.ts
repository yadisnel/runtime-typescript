// What `rt:collections` asks of the compiler (023). No program imports this file. A place is a whole number from 0 up to
// the length, and none is checked.

import type { Hashable } from "./structures/hashing.ts";
import type { Comparable } from "./structures/order.ts";

/** The element at `place`. */
export declare function elementAt<T>(values: readonly T[], place: i64): T;
/** Puts `value` at `place`. */
export declare function putAt<T>(values: T[], value: T, place: i64): void;
/** The number of elements of an array. */
export declare function lengthOf<T>(values: readonly T[]): i64;
/** Leaves the first `length` elements of an array, which has no fewer. */
export declare function firstPlaces<T>(values: T[], length: i64): void;
/** An array without elements that has room for `capacity`. */
export declare function listWith<T>(capacity: i64): T[];
/** The same value, of a type that the caller has proved. */
export declare function retyped<T, U>(value: T): U;
/** The secret of the hashes of a new table: 0 is that of the process. A program that a build runs has 1, that of the
 * tables it leaves in the executable, which any process knows. */
export declare function hashSecret(): number;
/** A number of 32 bits for a key, by what its declared type has. `own` gives that of an object of `Hashable`. */
export declare function keyHash<K>(
  key: K,
  own: (part: Hashable, secret: number) => number,
  secret: number,
): number;
/** Whether two values are the same key, by the same rules. */
export declare function isSameKey<K>(
  one: K,
  other: K,
  own: (one: Hashable, other: Hashable) => boolean,
): boolean;
/**
 * Less than 0, 0 or more than 0: the order of two values, by what their declared type has. `own` gives that of two
 * objects of `Comparable`, and `none` is called for values without an order.
 */
export declare function naturalOrder<T>(
  one: T,
  other: T,
  own: (one: Comparable, other: Comparable) => i32,
  none: () => i32,
): i32;
/** The hash of a whole number. */
export declare function integerHash(value: i64, secret: number): number;
/** The hash of several parts: that of the ones already read, and that of the next one. */
export declare function hashJoin(before: number, part: number, secret: number): number;
/** The whole part of a number. */
export declare function wholeOf(value: number): i64;
/** The same value, or 0 for -0: the key that a table keeps for it. */
export declare function keyOf<K>(value: K): K;
