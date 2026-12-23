// What `rt:collections` asks of the compiler (023). No program imports this file. A place is a whole number from 0 up to
// the length, and none is checked.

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
