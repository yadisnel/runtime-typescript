// The types that the functions of `rt:num` name.

/** The integer types. */
export type IntType = i32 | i64 | u8 | u32 | u64;

/** The number types. */
export type NumType = IntType | f32 | f64;

/** What a conversion to a type of number takes. */
export type NumSource = number | i64 | u64 | bigint | string;

/**
 * What `wrapping` and `saturating` take.
 * @example
 * ```ts
 * function low(value: IntSource): u8 {
 *   return u8.wrapping(value);
 * }
 * console.log(low(257)); // 1
 * ```
 */
export type IntSource = number | i64 | u64 | bigint;

/** Why a text is not a number of a type: `code` is `ERR_NUM_PARSE`, `ERR_INT_RANGE` or `ERR_DECIMAL_RANGE`. */
export type NumError = SyntaxError | RangeError;
