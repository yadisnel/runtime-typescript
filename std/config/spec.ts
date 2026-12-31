// The settings of an application: the type says which there are, and the specification where each one comes
// from.

import { snakeCase } from "rt:text";
import { jsonSchema } from "rt:validate";

import { fieldsOf, partsOf, textOf } from "./tree.ts";

/**
 * Where a setting comes from.
 * @example
 * ```ts
 * interface Settings { apiKey: string }
 * const apiKey: ConfigField<string> = { env: "API_KEY", default: "none", secret: true };
 * const settings = defineConfig<Settings>({ apiKey });
 * ```
 */
export interface ConfigField<T> {
  /** Its variable of the environment. When it is not given, `APP_` and the path of the field in upper snake case. */
  env?: string;
  /** Its value when neither the file nor the environment have one. */
  default?: T;
  /** Whether logs and errors show `***` in its place. */
  secret?: boolean;
  description?: string;
}

/** The types whose settings have no settings inside: a refinement of one of them is an object type for the checker, and a
 * class whose JSON is a text, as those of `rt:time`, is read from it. */
type Simple =
  | string
  | number
  | i32
  | i64
  | u8
  | u32
  | u64
  | f32
  | f64
  | bigint
  | boolean
  | readonly unknown[]
  | { toJSON(): string };

/** The specification of a setting; an object of settings has one for each of its fields. */
type Entry<T> = [T] extends [Simple]
  ? ConfigField<T>
  : [T] extends [object]
  ? ConfigSpec<T>
  : ConfigField<T>;

/** Where each field of a configuration comes from. */
export type ConfigSpec<T> = { readonly [K in keyof T]?: Entry<NonNullable<T[K]>> };

/** A setting. */
export interface Leaf {
  readonly kind: "leaf";
  readonly variable: string;
  /** What its JSON Schema says of it, by name, in JSON. */
  readonly schema: ReadonlyMap<string, string>;
  /** The JSON of its default. */
  readonly usual: string | undefined;
  readonly isSecret: boolean;
}

/** An object of settings. */
export interface Group {
  readonly kind: "group";
  readonly members: ReadonlyMap<string, Leaf | Group>;
  /** Whether it is left out when none of its settings has a value. */
  readonly isOptional: boolean;
}

function leafOf(schema: ReadonlyMap<string, string>, spec: string, path: readonly string[]): Leaf {
  const given = fieldsOf(spec);
  const variable = given.get("env");
  return {
    kind: "leaf",
    variable: variable === undefined
      ? `APP_${path.map((name) => snakeCase(name)).join("_").toUpperCase()}`
      : textOf(variable),
    schema,
    usual: given.get("default"),
    isSecret: given.get("secret") === "true",
  };
}

function groupOf(
  schema: ReadonlyMap<string, string>,
  spec: string,
  path: readonly string[],
  isOptional: boolean,
): Group {
  const given = fieldsOf(spec);
  const required = partsOf(schema.get("required") ?? "[]");
  const members = new Map<string, Leaf | Group>();
  for (const [name, json] of fieldsOf(schema.get("properties") ?? "{}")) {
    const [field, own, at] = [fieldsOf(json), given.get(name) ?? "{}", [...path, name]];
    const isLeftOut = !required.includes(JSON.stringify(name));
    members.set(
      name,
      field.has("properties") ? groupOf(field, own, at, isLeftOut) : leafOf(field, own, at),
    );
  }
  return { kind: "group", members, isOptional };
}

/** The settings of `T`, as `spec` describes them. */
export function settingsOf<T>(spec: ConfigSpec<T>): Group {
  const schema = fieldsOf(JSON.stringify(jsonSchema<T>()));
  if (!schema.has("properties")) {
    throw new TypeError("The settings of an application are an object with a field for each one");
  }
  return groupOf(schema, JSON.stringify(spec), [], false);
}
