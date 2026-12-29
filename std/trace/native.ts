// What `rt:trace` asks of the runtime (053). No program imports this file.

/** The number that the running code and what goes on after its `await`s have; 0 at first. */
export declare function taskContext(): i64;
/** Gives the running code another number, and gives the one it had. What already waits keeps its own. */
export declare function taskContextSet(context: i64): i64;
/** The nanoseconds since the epoch. */
export declare function timeNow(): i64;
/** What a key of `rt.toml`, as `telemetry.protocol`, or a variable of the environment says, or an empty text. */
export declare function programSetting(name: string): string;
/** The operations of `crates/rt-std-telemetry`. */
export declare function telemetryModule(): i64;
/** The number of the current core. */
export declare function coreId(): i32;
