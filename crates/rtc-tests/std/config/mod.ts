// The exports of `rt:config` as its contracts declare them, for the programs of the suites until `std/config` exists.

import type { HashMap } from "rt:collections";
import type { Result } from "rt:result";
import type { ValidationError } from "rt:validate";

export declare function defineConfig<T>(spec: ConfigSpec<T>): ConfigDef<T>;

export declare function config<T>(): Readonly<T>;

export declare function loadConfig<T>(def: ConfigDef<T>, sources?: { env?: HashMap<string, string>; files?: string[] }): Result<T, ValidationError>;

export declare function onConfigReload<T>(f: (next: Readonly<T>, previous: Readonly<T>) => void): void;

export declare const env: {
  get(name: string): string | undefined;
  require(name: string): string;
  all(): HashMap<string, string>;
};

// What the contracts name and do not declare.

export interface ConfigField<T> { env?: string; default?: T; secret?: boolean; description?: string }
export type ConfigSpec<T> = { readonly [K in keyof T]: ConfigField<T[K]> };
export interface ConfigDef<T> { readonly spec: ConfigSpec<T> }
