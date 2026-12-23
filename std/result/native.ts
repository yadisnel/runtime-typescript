// What `rt:result` asks of the compiler (019 FR-017).

/** The text of a value, as a template gives it. */
export declare function textOf<T>(value: T): string;
/** The same value, of a type that the caller has proved. */
export declare function retyped<T, U>(value: T): U;
/** The array or the tuple `Made` with these values, which the caller has proved that they fit. */
export declare function listOf<T, Made>(values: readonly T[]): Made;
