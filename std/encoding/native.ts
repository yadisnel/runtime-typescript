// What `rt:encoding` asks of the runtime (027). No program imports this file.

import type { Handle } from "../bytes/native.ts";

/**
 * The text of the bytes from `start` to `end`. `format` is 0 for base64, 1 for base32 and 2 for hexadecimal; 4 more for the
 * alphabet for URLs, that of Crockford or the upper case; and 8 more for the padding.
 */
export declare function bytesToEncoded(format: i32, bytes: Handle, start: i64, end: i64): string;
/**
 * Fills `bytes`, which has none in use, with those of a text: how many they are, or `!` of the place of the character that
 * does not belong. With 8 more in `format`, a base64 text is read as `strict` says.
 */
export declare function bytesFromEncoded(format: i32, bytes: Handle, text: string): i64;

/** The names of the properties of `T`. */
export declare function fieldKeys<T>(): string[];
/** The values of the properties of `value` in the order of `fieldKeys`, with an integer of 64 bits as its digits. */
export declare function fieldValues<T>(value: T): unknown[];

/**
 * Tells the parts of `value` to `tell`, in order: the kind of each one, by the constants of `parts.ts`, a count and a value.
 * The properties of `Classes` are the classes whose objects are one part.
 */
export declare function packed<T, Classes>(
  value: T,
  tell: (kind: i32, count: i64, held: unknown) => void,
): void;
