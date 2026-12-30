// What the scheduled jobs ask of the runtime (044). No program imports this file.

/** The zone with this name, or -1. */
export declare function zoneFind(name: string): i32;
/**
 * The second of the first run of a cron schedule after another second, on the clocks of a zone: the greatest `i64` when
 * it does not run again, and the least one for a text that is not a schedule.
 */
export declare function zoneCron(zone: i32, schedule: string, second: i64): i64;
/** The number of the current core. */
export declare function coreId(): i32;
/** What a key of `rt.toml`, as `jobs.catch_up`, says, or an empty text. */
export declare function programSetting(name: string): string;
/** Lets `task` run without anyone waiting for it: it handles its errors and never rejects. */
export declare function detached(task: Promise<void>): void;
