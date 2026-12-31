// What `rt:log` asks of the compiler and of the runtime. No program imports this file.

/** Gives an entry, a whole line, to the thread that writes. A full buffer drops it and counts it. */
export declare function logWrite(line: string): void;
/** Changes the entries that the runtime writes itself: lines `name=value` with the options of `configureLog`. */
export declare function logChange(options: string): void;
/** Writes an entry and every one before it, and ends the process with the code 1. */
export declare function logFatal(line: string): void;
/**
 * Sends the entries from then on to `stdout`, to `stderr` or to the file `output`, which is replaced at `maxBytes` when
 * it is over 0 and leaves `keep` old files. Under 0, nothing changes when a call before said an output. It gives the error of the system, or an empty text.
 */
export declare function logOpen(output: string, isFile: boolean, maxBytes: i64, keep: i32): string;
/** What a key of `rt.toml`, as `log.level`, or a variable of the environment says, or an empty text. */
export declare function programSetting(name: string): string;

/** The number of the current core. */
export declare function coreId(): i32;
/** The nanoseconds since the epoch. */
export declare function timeNow(): i64;
/** The division rounded towards zero, and what it leaves. */
export declare function quotientOf<T>(a: T, b: T): T;
export declare function remainderOf<T>(a: T, b: T): T;
export declare function numberOf(value: i64): number;
/** How many entries of the program were lost. */
export declare function logDropped(): i64;
