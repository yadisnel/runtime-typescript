// What `rt:fs` asks of the runtime (031). No program imports this file.

/** The address of the operations of `crates/rt-std-fs`. */
export declare function fsModule(): i64;
/** The same bits as an integer of another sign. */
export declare function wrapped<T, U>(value: T): U;
export declare function numberOf(value: i64): number;
export declare function wholeOf(value: number): i64;
