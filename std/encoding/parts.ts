// The kinds of the parts of a value that `packed` tells. The code generator has them in the same order.

/** `null`, or `undefined` in a list. */
export const NOTHING: i32 = 0;
/** A boolean, which is the count. */
export const BOOLEAN: i32 = 1;
/** A `number`, which is held. */
export const NUMBER: i32 = 2;
/** An `f32`, held as a `number`. */
export const SINGLE: i32 = 3;
/** An integer with a sign, which is the count. */
export const INTEGER: i32 = 4;
/** An integer without a sign, whose bits are the count. */
export const UNSIGNED: i32 = 5;
/** A `bigint`, which is held. */
export const BIGINT: i32 = 6;
export const TEXT: i32 = 7;
/** An object of one of the classes that `packed` was given. */
export const OBJECT: i32 = 8;
/** The start of a list, with how many elements it has. */
export const LIST: i32 = 9;
/** The start of a map, with how many keys it has and the object, which is held. */
export const MAP: i32 = 10;
/** The key of the next value. */
export const KEY: i32 = 11;
/** The end of a list or of a map. */
export const END: i32 = 12;
/** A value that has no form: a function, a symbol or a promise. */
export const OTHER: i32 = 13;
