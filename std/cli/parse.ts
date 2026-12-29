// The arguments of a process read as the fields of a command (039 FR-005). The outcome is a JSON text, which the command
// turns into the types of its fields.

import { environment } from "./process.ts";
import type { AnyCommand, Field, NamedField } from "./spec.ts";

/** What the arguments ask for. */
interface Asked {
  readonly wants: "run" | "help" | "version";
  /** The command, after those that hold it. */
  readonly path: readonly AnyCommand[];
  /** The JSON of the invocation, when nothing is wrong. */
  readonly json: string;
  readonly problems: readonly string[];
}

/** The texts given to each field, in order, and what is wrong with the arguments. */
interface Given {
  readonly args: Map<string, string[]>;
  readonly options: Map<string, string[]>;
  readonly problems: string[];
}

const I32_LIMIT = 2 ** 31;
/** The greatest integer of a `number`, through which every value goes. */
const SAFE_LIMIT = 2 ** 53;
const INTEGER = /^[+-]?\d+$/;
const DECIMAL = /^[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?$/;

/** How a person sees the type of a field. */
export function typeName(field: Field): string {
  const type = field.type;
  switch (type) {
    case "string":
      return "text";
    case "i32":
    case "i64":
      return "integer";
    case "f64":
      return "number";
    case "boolean":
      return "true|false";
    case "string[]":
      return "text...";
    default:
      return type.join("|");
  }
}

/** The JSON of a text as a value of a field, or `null` when it is not one. */
function jsonOf(field: Field, text: string): string | null {
  const type = field.type;
  switch (type) {
    case "string":
    case "string[]":
      return JSON.stringify(text);
    case "boolean":
      return text === "true" || text === "false" ? text : null;
    case "i32":
    case "i64": {
      const value = INTEGER.test(text) ? Number(text) : Number.NaN;
      const limit = type === "i32" ? I32_LIMIT : SAFE_LIMIT;
      const isInside = value >= -limit && value < limit && Number.isSafeInteger(value);
      return isInside ? String(value + 0) : null;
    }
    case "f64": {
      const value = DECIMAL.test(text) ? Number(text) : Number.NaN;
      return Number.isFinite(value) ? JSON.stringify(value) : null;
    }
    default:
      return type.includes(text) ? JSON.stringify(text) : null;
  }
}

/** The JSON of a field given as `texts`; `null` when it is left out or wrong, which `problems` then says. */
function valueOf(field: Field, shown: string, texts: readonly string[], problems: string[]):
  | string
  | null {
  const values: string[] = [];
  for (const text of texts) {
    const value = jsonOf(field, text);
    if (value === null) {
      problems.push(`${shown} is ${JSON.stringify(text)}, and it has to be ${expected(field)}`);
      return null;
    }
    values.push(value);
  }
  if (field.type === "string[]" && (values.length > 0 || field.default === undefined)) {
    if (values.length === 0 && field.required === true) {
      problems.push(`${shown} is missing`);
    }
    return `[${values.join(",")}]`;
  }
  const last = values.at(-1);
  if (last !== undefined) {
    return last;
  }
  if (field.default !== undefined) {
    return JSON.stringify(field.default);
  }
  if (field.required === true) {
    problems.push(`${shown} is missing`);
  }
  return field.type === "boolean" ? "false" : null;
}

function expected(field: Field): string {
  switch (field.type) {
    case "i32":
      return "an integer of 32 bits";
    case "i64":
      return "an integer of at most 53 bits";
    case "f64":
      return "a number";
    case "boolean":
      return "true or false";
    default:
      return `one of ${typeName(field).replaceAll("|", ", ")}`;
  }
}

/** The JSON object of some fields. */
function objectOf(
  fields: readonly NamedField[],
  given: ReadonlyMap<string, string[]>,
  shown: (name: string) => string,
  problems: string[],
): string {
  const members: string[] = [];
  for (const { name, field } of fields) {
    const variable = field.env === undefined ? undefined : environment().get(field.env);
    const written = given.get(name);
    const isFromEnvironment = written === undefined && variable !== undefined;
    const place = isFromEnvironment ? `${field.env ?? ""} (for ${shown(name)})` : shown(name);
    const texts = written ?? (variable === undefined ? [] : [variable]);
    const value = valueOf(field, place, texts, problems);
    if (value !== null) {
      members.push(`${JSON.stringify(name)}:${value}`);
    }
  }
  return `{${members.join(",")}}`;
}

/** Adds a text to those of a field. */
function give(to: Map<string, string[]>, name: string, text: string): void {
  const texts = to.get(name);
  if (texts === undefined) {
    to.set(name, [text]);
  } else {
    texts.push(text);
  }
}

/** Reads the option at `at` of `argv`, and gives where the next argument is. */
function readOption(
  command: AnyCommand,
  argv: readonly string[],
  at: number,
  given: Given,
): number {
  const written = argv[at] ?? "";
  const isLong = written.startsWith("--");
  const equals = isLong ? written.indexOf("=") : -1;
  const flag = isLong ? written.slice(0, equals < 0 ? undefined : equals) : written.slice(0, 2);
  const attached = isLong
    ? (equals < 0 ? undefined : written.slice(equals + 1))
    : (written.length > 2 ? written.slice(2) : undefined);
  const matches = ({ name, field }: NamedField): boolean =>
    isLong ? flag === `--${name}` : field.short !== undefined && flag === `-${field.short}`;
  const found = command.options.find(matches);
  if (found === undefined) {
    const negated = command.options.find(({ name, field }) =>
      field.type === "boolean" && written === `--no-${name}`);
    if (negated === undefined) {
      given.problems.push(`${flag} is not an option of ${command.name}`);
    } else {
      give(given.options, negated.name, "false");
    }
    return at + 1;
  }
  if (found.field.type === "boolean") {
    give(given.options, found.name, isLong ? attached ?? "true" : "true");
    if (!isLong && attached !== undefined) {
      // `-ab` is `-a -b`.
      return readOption(
        command,
        [...argv.slice(0, at), `-${attached}`, ...argv.slice(at + 1)],
        at,
        given,
      );
    }
    return at + 1;
  }
  const next = attached ?? argv[at + 1];
  if (next === undefined) {
    given.problems.push(`${flag} needs a value: ${typeName(found.field)}`);
    return at + 1;
  }
  give(given.options, found.name, next);
  return at + (attached === undefined ? 2 : 1);
}

/** Gives the arguments that are no options to the fields of the command, in order; the last one may take several. */
function givePlaces(command: AnyCommand, places: readonly string[], given: Given): void {
  let next = 0;
  for (const text of places) {
    const field = command.args[next];
    if (field === undefined) {
      const names = command.subcommands.map((sub) => sub.name);
      const known = names.length === 0 ? "" : `; its commands are ${names.join(", ")}`;
      given.problems.push(`${command.name} does not take ${JSON.stringify(text)}${known}`);
      return;
    }
    give(given.args, field.name, text);
    if (field.field.type !== "string[]") {
      next += 1;
    }
  }
}

/** Whether an argument is an option: a negative number is a value. */
function isOption(command: AnyCommand, text: string): boolean {
  if (!text.startsWith("-") || text === "-") {
    return false;
  }
  return !DECIMAL.test(text) ||
    command.options.some(({ field }) => text.startsWith(`-${field.short ?? "-"}`));
}

/** Reads the arguments of `root`, or of the command inside of it that they name. */
export function read(root: AnyCommand, argv: readonly string[]): Asked {
  let command = root;
  const path = [root];
  const given: Given = { args: new Map(), options: new Map(), problems: [] };
  const places: string[] = [];
  let at = 0;
  while (at < argv.length) {
    const text = argv[at] ?? "";
    if (text === "--") {
      places.push(...argv.slice(at + 1));
      break;
    }
    const isOwn = command.options.some(({ name, field }) =>
      text === `--${name}` || text === `-${field.short ?? "-"}`);
    if (!isOwn && (text === "--help" || text === "-h")) {
      return { wants: "help", path, json: "", problems: [] };
    }
    if (!isOwn && text === "--version" && root.version !== undefined) {
      return { wants: "version", path, json: "", problems: [] };
    }
    if (isOption(command, text)) {
      at = readOption(command, argv, at, given);
      continue;
    }
    const sub = places.length === 0
      ? command.subcommands.find((one) => one.name === text)
      : undefined;
    if (sub === undefined) {
      places.push(text);
    } else {
      for (const name of given.options.keys()) {
        given.problems.push(
          `--${name} is an option of ${command.name}, not of ${command.name} ${sub.name}`,
        );
      }
      given.options.clear();
      command = sub;
      path.push(sub);
    }
    at += 1;
  }
  givePlaces(command, places, given);
  const args = objectOf(command.args, given.args, (name) => `<${name}>`, given.problems);
  const options = objectOf(command.options, given.options, (name) => `--${name}`, given.problems);
  if (!command.runs && command.subcommands.length > 0 && given.problems.length === 0) {
    given.problems.push(
      `${command.name} needs a command: ${command.subcommands.map((sub) => sub.name).join(", ")}`,
    );
  }
  return {
    wants: "run",
    path,
    json: `{"args":${args},"options":${options}}`,
    problems: given.problems,
  };
}
