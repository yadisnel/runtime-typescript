// The exports of `rt:cli` as its contracts declare them, for the programs of the suites until `std/cli` exists.

import type { Result } from "rt:result";

export declare const style: { bold(s: string): string; dim(s: string): string; italic(s: string): string; underline(s: string): string; red(s: string): string; green(s: string): string; yellow(s: string): string; blue(s: string): string; magenta(s: string): string; cyan(s: string): string; gray(s: string): string };

export declare function supportsColor(stream?: "stdout" | "stderr"): boolean;

export declare function args(): string[];

export declare function exit(code?: i32): never;

export declare class ProgressBar {
  update(done: i64, label?: string): void;
  finish(message?: string): void;
}

export declare class Spinner {
  stop(message?: string): void;
}

export declare const cli: {
  command<A extends ArgSpec<A>, O extends OptionSpec<O>>(def: { name: string; description: string; version?: string; args?: A; options?: O; subcommands?: Command[]; run?: (input: { args: Parsed<A>; options: Parsed<O> }) => void | Promise<void> }): Command;
  run(cmd: Command, argv?: string[]): Promise<never>;
  parse<A, O>(cmd: Command, argv: string[]): Result<{ args: Parsed<A>; options: Parsed<O>; path: string[] }, CliError>;
  help(cmd: Command, path?: string[]): string;
  completions(cmd: Command, shell: "bash" | "zsh" | "fish"): string;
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

// What the contracts name and do not declare.

export interface ArgField { type?: "string" | "number" | "boolean"; description?: string; required?: boolean; default?: string | number | boolean }
export type ArgSpec<A> = { readonly [K in keyof A]: ArgField };
export interface OptionField extends ArgField { short?: string; env?: string }
export type OptionSpec<O> = { readonly [K in keyof O]: OptionField };
export interface Command { readonly name: string; readonly description: string }
type Value<F> = F extends { type: "number" } ? number : F extends { type: "boolean" } ? boolean : string;
export type Parsed<S> = { readonly [K in keyof S]: Value<S[K]> };
export interface CliError extends Error { readonly code: string }
