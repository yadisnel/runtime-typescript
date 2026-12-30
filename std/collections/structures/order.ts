import { naturalOrder } from "../native.ts";

/**
 * What a class has to have a natural order.
 * @example
 * ```ts
 * class Version implements Comparable {
 *   readonly major: i32;
 *
 *   constructor(major: i32) {
 *     this.major = major;
 *   }
 *
 *   compareTo(other: Version): i32 {
 *     return this.major - other.major;
 *   }
 * }
 * console.log(new Version(1).compareTo(new Version(2))); // -1
 * ```
 */
export interface Comparable {
  /** Less than 0 when this one comes before `other`, 0 when they are equal and more than 0 when it comes after. */
  compareTo(other: this): i32;
}

/** Whether two values are the same key: a NaN is equal to itself. */
export function sameKey<K>(one: K, other: K): boolean {
  return one === other || (one !== one && other !== other);
}

function orderOfOwn(one: Comparable, other: Comparable): i32 {
  return one.compareTo(other);
}

function noOrder(): i32 {
  throw new TypeError("These values have no natural order: give the function that compares them");
}

/** The natural order of two values: less than 0, 0 or more than 0. */
export function orderOf<T>(one: T, other: T): i32 {
  return naturalOrder<T>(one, other, orderOfOwn, noOrder);
}
