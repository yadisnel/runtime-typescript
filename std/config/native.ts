// What `rt:config` asks of the process (039 `contracts/api-process.md`). No program imports this file.

/** The folder of the executable, or an empty text. */
export declare function processFolder(): string;
/** The settings file at a path: nothing, `=` and its JSON, or `!` and what is wrong with it. */
export declare function settingsRead(path: string, reloads: i64): string;
/** How many times the settings were reloaded. */
export declare function reloadCount(): i64;
/** Waits for the reload after the `seen` that the program knows of. */
export declare function reloadWait(seen: i64): Promise<void>;
