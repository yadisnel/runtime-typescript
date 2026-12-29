// What `rt:config` asks of the process (039 `contracts/api-process.md`). No program imports this file.

/** The folder of the executable, or an empty text. */
export declare function processFolder(): string;
/** The settings file at a path: nothing, `=` and its JSON, or `!` and what is wrong with it. */
export declare function settingsRead(path: string, reloads: i64): string;
/** Says what is wrong with the settings, once for all the cores, and ends the process with a code that is not 0. */
export declare function settingsTell(text: string, reloads: i64, code: i32): void;
/** How many times the settings were reloaded. */
export declare function reloadCount(): i64;
/** Waits for the reload after the `seen` that the program knows of. */
export declare function reloadWait(seen: i64): Promise<void>;
