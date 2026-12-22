// What the language core asks of the compiler and of the runtime (019 FR-017). No program imports this module.

/** The element at `index`, a whole number from 0 up to the length. It is not checked. */
export declare function elementAt<T>(values: readonly T[], place: number): T;
/** `value` without its decimals: 0 for a NaN, and the nearest `i64` for one out of its range. */
export declare function integer(value: number): number;
/** The same value, of a type that the caller has proved. */
export declare function retyped<T, U>(value: T): U;
/** Appends `value` to `values`, or its elements when it is an array, those of an element too while `depth` allows. */
export declare function flatInto<T, U>(values: U[], value: T, depth: number): void;
/** The text of a value, as a template gives it. */
export declare function textOf<T>(value: T): string;

// The functions of the runtime over strings: `stringSlice` is `rt_string_slice` of 010 `contracts/api-rt-abi.md`. They
// take whole numbers: `integer` of what they are given.

export declare function stringCharAt(text: string, place: number): string;
export declare function stringCharCodeAt(text: string, place: number): number;
export declare function stringCodePointAt(text: string, place: number): number;
export declare function stringEndsWith(text: string, search: string, end: number): boolean;
export declare function stringFromCodePoint(point: number): string;
export declare function stringIndexOf(text: string, search: string, from: number): number;
export declare function stringIsWellFormed(text: string): boolean;
export declare function stringJoin(parts: readonly string[], separator: string): string;
export declare function stringLastIndexOf(text: string, search: string, from: number): number;
export declare function stringLength(text: string): number;
export declare function stringPad(
  text: string,
  length: number,
  fill: string,
  atEnd: boolean,
): string;
export declare function stringRepeat(text: string, times: number): string;
export declare function stringReplace(
  text: string,
  search: string,
  replacement: string,
  all: boolean,
): string;
export declare function stringSlice(text: string, start: number, end: number): string;
export declare function stringSplit(text: string, separator: string, limit: number): string[];
export declare function stringStartsWith(text: string, search: string, position: number): boolean;
export declare function stringSubstring(text: string, start: number, end: number): string;
export declare function stringToLowerCase(text: string): string;
export declare function stringToUpperCase(text: string): string;
export declare function stringToWellFormed(text: string): string;
export declare function stringTrim(text: string, sides: number): string;
