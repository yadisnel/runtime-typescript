// The exports of `rt:config` as its contract declares them, for the programs of the suites that have no `std`.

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

export declare function configJson(): string;

// What the contract names and does not declare.

export interface ConfigField<T> { env?: string; default?: T; secret?: boolean; description?: string }
type Entry<T> = [T] extends [string | number | i32 | i64 | u8 | u32 | u64 | f32 | f64 | bigint | boolean | readonly unknown[]] ? ConfigField<T> : [T] extends [object] ? ConfigSpec<T> : ConfigField<T>;
export type ConfigSpec<T> = { readonly [K in keyof T]?: Entry<NonNullable<T[K]>> };
export interface ConfigDef<T> { readonly spec: ConfigSpec<T> }
