// What `rt:num` asks of the compiler (022 FR-003). No program imports this file. `T` is always the type of an integer
// here, unless a declaration says otherwise, and each call is compiled for the types it is given.

/** `value` without its fraction as a `T`; `null` when `T` does not hold it, and for a `NaN`. */
export declare function fitting<S, T>(value: S): T | null;
/** The low bits of `value` without its fraction, as many as a `T` has; 0 for a `NaN` and the infinities. */
export declare function wrapped<S, T>(value: S): T;
/** The value of the float type `T` nearest to a number. */
export declare function nearest<S, T>(value: S): T;
/** The least and the greatest `T`. */
export declare function leastOf<T>(): T;
export declare function greatestOf<T>(): T;

/** The exact result, or `null` when `T` does not hold it. */
export declare function addOrNull<T>(a: T, b: T): T | null;
export declare function subOrNull<T>(a: T, b: T): T | null;
export declare function mulOrNull<T>(a: T, b: T): T | null;
/** The low bits of the result. */
export declare function addWrapping<T>(a: T, b: T): T;
export declare function subWrapping<T>(a: T, b: T): T;
export declare function mulWrapping<T>(a: T, b: T): T;
/** The division rounded towards zero, which throws for a divisor of 0. */
export declare function quotientOf<T>(a: T, b: T): T;
/** What that division leaves, with the sign of `a`. */
export declare function remainderOf<T>(a: T, b: T): T;

export declare function onesOf<T>(a: T): i32;
export declare function zerosBefore<T>(a: T): i32;
export declare function zerosAfter<T>(a: T): i32;
/** The bits moved `count` places up, those that fall off brought in below. The count is taken modulo the width. */
export declare function rotated<T>(a: T, count: i32): T;
export declare function bytesReversed<T>(a: T): T;

/** The low 64 bits of an integer in two's complement. */
export declare function bigintLow(value: bigint): i64;

/** The bits of a `decimal`. The compiler knows them by the name of the property, which nothing reads. */
export interface Digits {
  readonly digits$: never;
}

// The arithmetic of `decimal`, which the runtime has. A mode is its place in `RoundingMode`, and a scale is from 0 to 28.
// They throw the errors of `decimal`.
export declare function decimalAdd(a: Digits, b: Digits): Digits;
export declare function decimalMultiply(a: Digits, b: Digits): Digits;
/** With a scale below 0 the quotient keeps as many digits as fit. */
export declare function decimalDivide(a: Digits, b: Digits, scale: i32, mode: i32): Digits;
export declare function decimalRemainder(a: Digits, b: Digits): Digits;
export declare function decimalNegate(a: Digits): Digits;
/** -1, 0 or 1. */
export declare function decimalCompare(a: Digits, b: Digits): i32;
export declare function decimalRound(a: Digits, scale: i32, mode: i32): Digits;
/** `a` with exactly `scale` digits after the point. */
export declare function decimalWithScale(a: Digits, scale: i32): Digits;
export declare function decimalScale(a: Digits): i32;
export declare function decimalParse(text: string): Digits;
export declare function decimalFromLong(value: i64): Digits;
export declare function decimalFromNumber(value: f64, scale: i32, mode: i32): Digits;
export declare function decimalToLong(a: Digits, mode: i32): i64;
export declare function decimalToNumber(a: Digits): f64;
export declare function decimalToString(a: Digits): string;
