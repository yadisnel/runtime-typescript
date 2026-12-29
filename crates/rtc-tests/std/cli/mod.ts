// The exports of `rt:cli` as its contract declares them, for the programs of the suites that have no `std`.

import type { Result } from "rt:result";

export declare const style: { bold(s: string): string; dim(s: string): string; italic(s: string): string; underline(s: string): string; red(s: string): string; green(s: string): string; yellow(s: string): string; blue(s: string): string; magenta(s: string): string; cyan(s: string): string; gray(s: string): string };

export declare function supportsColor(stream?: "stdout" | "stderr"): boolean;

export declare function args(): string[];

export declare function exit(code?: i32): never;

export declare class CliError extends Error { readonly code: "ERR_CLI_USAGE"; readonly problems: readonly string[]; }

export declare class ProgressBar {
  update(done: i64, label?: string): void;
  finish(message?: string): void;
}

export declare class Spinner {
  stop(message?: string): void;
}

export declare const cli: {
  command<const A extends ArgSpec<A> = None, const O extends OptionSpec<O> = None>(definition: { name: string; description: string; version?: string; args?: A; options?: O; subcommands?: readonly AnyCommand[]; run?: (input: { args: Parsed<A>; options: Parsed<O> }) => void | Promise<void> }): Command<A, O>;
  run(cmd: AnyCommand, argv?: readonly string[]): Promise<never>;
  parse<A, O>(cmd: Command<A, O>, argv: readonly string[]): Result<{ args: Parsed<A>; options: Parsed<O> }, CliError>;
  help(cmd: AnyCommand, path?: readonly string[]): string;
  completions(cmd: AnyCommand, shell: "bash" | "zsh" | "fish"): string;
};

export declare const prompt: {
  text(message: string, options?: { default?: string; validate?: (s: string) => string | null }): Promise<string>;
  password(message: string): Promise<string>;
  confirm(message: string, options?: { default?: boolean }): Promise<boolean>;
  select<T extends string>(message: string, choices: readonly T[], options?: { default?: T }): Promise<T>;
};

export declare const progress: {
  bar(options: { total: i64; label?: string }): ProgressBar;
  spinner(label: string): Spinner;
};

// What the contract names and does not declare.

export type FieldType = "string" | "i32" | "i64" | "f64" | "boolean" | "string[]" | readonly string[];
export interface Field { readonly type: FieldType; readonly default?: string | number | boolean | readonly string[]; readonly required?: boolean; readonly short?: string; readonly env?: string; readonly description?: string }
export interface None { readonly none?: { readonly type: "boolean" } }
export type ArgSpec<A> = { readonly [K in keyof A]: Field };
export type OptionSpec<O> = { readonly [K in keyof O]: Field };
type Named<T> = T extends "string" ? string : T extends "i32" ? i32 : T extends "i64" ? i64 : T extends "f64" ? f64 : T extends "boolean" ? boolean : T extends "string[]" ? string[] : T extends readonly (infer Text)[] ? Text : never;
type Value<F> = F extends { type: infer T } ? T extends "boolean" | "string[]" ? Named<T> : F extends { default: unknown } | { required: true } ? Named<T> : Named<T> | undefined : never;
export type Parsed<S> = { readonly [K in keyof S]: Value<S[K]> };
export interface AnyCommand { readonly name: string; readonly description: string }
export interface Command<A, O> extends AnyCommand { readonly read: (json: string) => { readonly args: Parsed<A>; readonly options: Parsed<O> } }
