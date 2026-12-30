// What `rt:trace` asks of the runtime (053). No program imports this file.

/** The nanoseconds since the epoch. */
export declare function timeNow(): i64;
/** What a key of `rt.toml`, as `telemetry.protocol`, or a variable of the environment says, or an empty text. */
export declare function programSetting(name: string): string;
/** The operations of `crates/rt-std-telemetry`. */
export declare function telemetryModule(): i64;
/** The number of the current core. */
export declare function coreId(): i32;
