// What `rt:json` asks of the compiler and of the runtime (026 `contracts/api-rt-abi-json.md`). No program imports this file.
//
// `reader` is an array that `jsonReadOpen` fills: every other function takes it with the text it was opened for.

import type { decimal } from "../num/decimal.ts";
import type { Refine } from "../web/native.ts";

/** Makes a `decimal` from its text. */
type DecimalOf = (text: string) => decimal;

/** The object of a class of the library that a text writes, by the name of the class; `undefined` when it writes none. */
type ObjectOf = (name: string, text: string) => unknown;

/** Reads the next value as a `T`. It adds to `parts` five texts for each problem, as the validators of `rt:validate` do,
 * with the place of the value in the text where they have its path. What it gives then is no `T`. */
export declare function decoded<T>(
  text: string,
  reader: i64[],
  parts: string[],
  refine: Refine,
  decimalOf: DecimalOf,
  objectOf: ObjectOf,
): T;
/** The same for an object type whose fields have the names `names` in the text, in the order of `fieldNames`. */
export declare function decodedAs<T>(
  text: string,
  reader: i64[],
  parts: string[],
  refine: Refine,
  decimalOf: DecimalOf,
  objectOf: ObjectOf,
  names: string,
  isStrict: boolean,
): T;
/** The names of the fields of an object type, one in each line, with `\n` for a line feed and `\\` for a backslash. */
export declare function fieldNames<T>(): string;

export declare function jsonReadOpen(text: string, reader: i64[]): void;
/** 1 for `null`, 2 for a boolean, 3 for a number, 4 for a string, 5 for an array and 6 for an object. */
export declare function jsonReadNext(text: string, reader: i64[]): i64;
export declare function jsonReadEnter(text: string, reader: i64[]): void;
/** 1 when the array or the object has another entry, and 2 when it ended. */
export declare function jsonReadMore(text: string, reader: i64[]): i64;
export declare function jsonReadKey(text: string, reader: i64[]): string;
export declare function jsonReadText(text: string, reader: i64[]): string;
export declare function jsonReadRaw(text: string, reader: i64[]): string;
export declare function jsonReadEnd(text: string, reader: i64[]): void;
/** The JSON pointers of the places that a decoder noted. */
export declare function jsonReadPaths(text: string, reader: i64[], places: string[]): string[];
/** The text without the values that a repeated key takes the place of. */
export declare function jsonReadUnique(text: string, reader: i64[]): string;
