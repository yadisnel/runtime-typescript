// What `rt:net` asks of the runtime (032). No program imports this file.

/** The address of the operations of `crates/rt-std-net`. */
export declare function netModule(): i64;
export declare function wholeOf(value: number): i64;
/** The same bits as an integer of another sign. */
export declare function wrapped<T, U>(value: T): U;
export declare function numberOf(value: i64): number;
