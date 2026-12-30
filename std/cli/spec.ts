// What a command takes (039 FR-005): its fields, the types that they give, and the command itself.

/** The type of a value: one of the names, or the texts that it may be. */
export type FieldType =
  | "string"
  | "i32"
  | "i64"
  | "f64"
  | "boolean"
  | "string[]"
  | readonly string[];

/** An argument or an option of a command. */
export interface Field {
  readonly type: FieldType;
  /** The value when nobody gives it. */
  readonly default?: string | number | boolean | readonly string[];
  /** Whether it is an error to leave it out. */
  readonly required?: boolean;
  /** The letter of an option: `p` for `-p`. */
  readonly short?: string;
  /** The variable of the environment that gives an option that is left out. */
  readonly env?: string;
  readonly description?: string;
}

/** The arguments of a command, by their names. */
export type ArgSpec<A> = { readonly [K in keyof A]: Field };
/** The options of a command, by their names. */
export type OptionSpec<O> = { readonly [K in keyof O]: Field };

type Named<T> = T extends "string"
  ? string
  : T extends "i32"
  ? i32
  : T extends "i64"
  ? i64
  : T extends "f64"
  ? f64
  : T extends "boolean"
  ? boolean
  : T extends "string[]"
  ? string[]
  : T extends readonly (infer Text)[]
  ? Text
  : never;

/** The type of the value of a field: it may be `undefined` when it is left out and nothing takes its place. */
type Value<F> = F extends { type: infer T }
  ? T extends "boolean" | "string[]"
      ? Named<T>
      : F extends { default: unknown } | { required: true }
      ? Named<T>
      : Named<T> | undefined
  : never;

/** The values of the fields of a command. */
export type Parsed<S> = { readonly [K in keyof S]: Value<S[K]> };

/** What a person asked of a command. */
export interface Invocation<A, O> {
  readonly args: Parsed<A>;
  readonly options: Parsed<O>;
}

/** A field with its name. */
export interface NamedField {
  readonly name: string;
  readonly field: Field;
}

/** A command, whatever its fields are. */
export interface AnyCommand {
  readonly name: string;
  readonly description: string;
  readonly version: string | undefined;
  readonly args: readonly NamedField[];
  readonly options: readonly NamedField[];
  readonly subcommands: readonly AnyCommand[];
  /** Whether it does something of its own, besides having subcommands. */
  readonly runs: boolean;
  /** Runs it with the JSON of an invocation. */
  readonly start: (json: string) => Promise<void>;
}

/** A command that `cli.command` makes. */
export interface Command<A, O> extends AnyCommand {
  /** The invocation of a JSON text. */
  readonly read: (json: string) => Invocation<A, O>;
}
