// What `rt:cache` asks of the runtime (066). No program imports this file.

/**
 * A text that says what a list has, with all that it reaches: two lists have the same one only when they are equal. A
 * value without a copy throws a `TypeError` with the code `ERR_NOT_SENDABLE`.
 */
export declare function valueKey<T>(list: readonly T[]): string;
/** The bytes that a list takes in the heap, with all that it reaches. */
export declare function valueSize<T>(list: readonly T[]): i64;
/** What a key of `rt.toml`, as `cache.max_bytes`, says, or an empty text. */
export declare function programSetting(name: string): string;
/** Lets `task` run without anyone waiting for it: it handles its errors and never rejects. */
export declare function detached(task: Promise<void>): void;
