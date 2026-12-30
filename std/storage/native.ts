// What `rt:storage` asks of the runtime (051). No program imports this file.

/** The address of the operations of `crates/rt-std-storage`. */
export declare function storageModule(): i64;

/** What the environment or `rt.toml` sets of the program; empty when nothing does. */
export declare function programSetting(name: string): string;
