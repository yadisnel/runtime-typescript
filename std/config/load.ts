// The settings read from their sources: the defaults, then the files, then the environment.

import type { HashMap } from "rt:collections";
import { json } from "rt:json";
import { err, ok, type Result } from "rt:result";
import { ValidationError, type ValidationIssue } from "rt:validate";

import { environment } from "../cli/process.ts";
import { processFolder, settingsRead } from "./native.ts";
import { MASK, remember } from "./secrets.ts";
import type { Group, Leaf } from "./spec.ts";
import { fieldsOf, isObject, partsOf, textOf } from "./tree.ts";

/** The name of the settings file, beside the executable. */
const FILE = "rt.config.toml";

/** Where the settings are read from, instead of the environment and the file of the process. */
export interface ConfigSources {
  env?: HashMap<string, string>;
  files?: string[];
}

/** What a load has read. */
interface Reading {
  readonly variables: (name: string) => string | undefined;
  readonly issues: ValidationIssue[];
  /** The settings with a value, by their JSON pointer: what was given, to show it. */
  readonly given: Map<string, string>;
}

/** The settings, and what a person should know of them. */
export interface Loaded<T> {
  readonly value: T;
  readonly warnings: readonly string[];
}

function issue(path: string, code: ValidationIssue["code"], message: string): ValidationIssue {
  return { path, code, message, params: { expected: "", received: "" } };
}

/** The JSON of the tables of the files, in order, and what is wrong with them. */
function tablesOf(
  files: readonly string[] | undefined,
  reloads: i64,
  issues: ValidationIssue[],
): string[] {
  const named = environment().get("RT_CONFIG");
  const usual = named ?? `${processFolder()}/${FILE}`;
  const tables: string[] = [];
  for (const path of files ?? [usual]) {
    const text = settingsRead(path, reloads);
    if (text.startsWith("=")) {
      tables.push(text.slice(1));
    } else if (text !== "") {
      issues.push(...text.slice(1).split("\n").map((line) => issue(path, "format", line)));
    } else if (files !== undefined || named !== undefined) {
      issues.push(issue(path, "required", "there is no such file"));
    }
  }
  return tables;
}

/** The JSON of a text of the environment, as a value of the type of the setting. What is not one stays a text. */
function jsonOf(leaf: Leaf, text: string): string {
  const quoted = JSON.stringify(text);
  const type = leaf.schema.get("type");
  const isChoice =
    partsOf(leaf.schema.get("enum") ?? "[]").includes(quoted) ||
    leaf.schema.get("const") === quoted;
  if (type === '"string"' || isChoice) {
    return quoted;
  }
  if (type === '"array"' && !text.trimStart().startsWith("[")) {
    const isText = fieldsOf(leaf.schema.get("items") ?? "{}").get("type") === '"string"';
    const parts = text === "" ? [] : text.split(",").map((part) => part.trim());
    return `[${parts.map((part) => (isText ? JSON.stringify(part) : literalOf(part))).join(",")}]`;
  }
  return literalOf(text);
}

/** A text that is JSON as it is, and any other one as a string. */
function literalOf(text: string): string {
  try {
    return JSON.stringify(JSON.parse(text));
  } catch {
    return JSON.stringify(text);
  }
}

/** The JSON of a setting, or `undefined` when nothing gives it; `tables` has what each file says of it. */
function leafJson(
  leaf: Leaf,
  tables: readonly (string | undefined)[],
  pointer: string,
  reading: Reading,
): string | undefined {
  const text = reading.variables(leaf.variable);
  const written = tables.findLast((table) => table !== undefined);
  const json = text === undefined ? written : jsonOf(leaf, text);
  if (json === undefined) {
    return leaf.usual;
  }
  reading.given.set(pointer, text === undefined ? json : JSON.stringify(text));
  if (leaf.isSecret) {
    remember(text ?? (json.startsWith('"') ? textOf(json) : json));
  }
  return json;
}

/** A name as a part of a JSON pointer. */
function partOf(name: string): string {
  return name.replaceAll("~", "~0").replaceAll("/", "~1");
}

function groupJson(
  group: Group,
  tables: readonly (string | undefined)[],
  pointer: string,
  reading: Reading,
): string | undefined {
  const members: string[] = [];
  const fields = tables.map((table) => fieldsOf(table ?? ""));
  for (const [name, member] of group.members) {
    const values = fields.map((table) => table.get(name));
    const at = `${pointer}/${partOf(name)}`;
    const json = member.kind === "leaf"
      ? leafJson(member, values, at, reading)
      : groupJson(member, values, at, reading);
    if (json !== undefined) {
      members.push(`${JSON.stringify(name)}:${json}`);
    }
  }
  const isLeftOut = members.length === 0 && group.isOptional;
  return isLeftOut ? undefined : `{${members.join(",")}}`;
}

/** The names of a table that no setting has, and the settings that are no table and have to be one. */
function unknownIn(group: Group, table: string, path: string): string[] {
  const found: string[] = [];
  for (const [name, value] of fieldsOf(table)) {
    const member = group.members.get(name);
    if (member === undefined) {
      found.push(`${path}${name} is no setting of the application`);
    } else if (member.kind === "group") {
      const own = isObject(value)
        ? unknownIn(member, value, `${path}${name}.`)
        : [`${path}${name} has to be a table`];
      found.push(...own);
    }
  }
  return found;
}

/** The setting that holds the value at a JSON pointer, with its own pointer. */
function leafAt(group: Group, pointer: string): [string, Leaf] | null {
  let place: Leaf | Group = group;
  let at = "";
  for (const part of pointer.split("/").slice(1)) {
    if (place.kind === "leaf") {
      break;
    }
    const next: Leaf | Group | undefined = place.members.get(
      part.replaceAll("~1", "/").replaceAll("~0", "~"),
    );
    if (next === undefined) {
      return null;
    }
    place = next;
    at += `/${part}`;
  }
  return place.kind === "leaf" ? [at, place] : null;
}

/** A problem of the settings, told with the variable of the setting: whoever deploys knows that name. */
function explained(
  group: Group,
  found: ValidationIssue,
  given: ReadonlyMap<string, string>,
): ValidationIssue {
  const place = leafAt(group, found.path);
  if (place === null) {
    return found;
  }
  const [at, leaf] = place;
  const written = given.get(at);
  if (written === undefined && found.code === "required") {
    return {
      ...found,
      path: leaf.variable,
      message: `required, set it in the environment or ${FILE}`,
    };
  }
  const got = leaf.isSecret ? MASK : written ?? leaf.usual ?? "nothing";
  const isType = found.code === "type" || found.code === "integer" || found.code === "enum";
  const message = isType
    ? `expected ${found.params.expected}, got ${got}`
    : `${found.message} It is ${got}.`;
  return { ...found, path: leaf.variable, message };
}

/** Reads the settings of `group`, whose type is `T`. */
export function load<T>(group: Group, sources: ConfigSources, reloads: i64): Result<
  Loaded<T>,
  ValidationError
> {
  const env = sources.env;
  const reading: Reading = {
    variables: (name) => (env === undefined ? environment().get(name) : env.get(name)),
    issues: [],
    given: new Map(),
  };
  const tables = tablesOf(sources.files, reloads, reading.issues);
  const written = groupJson(group, tables, "", reading) ?? "{}";
  // This also makes the objects of a class that JSON writes as a text, such as a `Duration`.
  const read = json.tryParse<T>(written);
  if (read.isErr()) {
    const { error } = read;
    if (error instanceof SyntaxError) {
      throw error;
    }
    reading.issues.push(...error.issues.map((found) => explained(group, found, reading.given)));
  }
  if (read.isErr() || reading.issues.length > 0) {
    return err(new ValidationError(reading.issues));
  }
  return ok({
    value: read.value,
    warnings: tables.flatMap((table) => unknownIn(group, table, "")),
  });
}
