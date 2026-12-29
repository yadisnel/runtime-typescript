// The help of a command (039 FR-005), made from its fields.

import { i64 } from "rt:num";
import { displayWidth, wrap } from "rt:text";

import { terminalColumns } from "./native.ts";
import { typeName } from "./parse.ts";
import type { AnyCommand, Field, NamedField } from "./spec.ts";
import { STDOUT } from "./style.ts";

/** The width of the help where there is no terminal, and the widest one. */
const USUAL_WIDTH = 80;
const MAX_WIDTH = 100;
/** The least space for what a line explains, however narrow the terminal is. */
const MIN_TEXT = 20;
/** The widest first column; a longer one goes in a line of its own. */
const MAX_FIRST = 32;
const MARGIN = "  ";

type Row = readonly [first: string, text: string];

function widthOf(): number {
  const columns = Number(terminalColumns(STDOUT));
  return columns === 0 ? USUAL_WIDTH : Math.min(columns, MAX_WIDTH);
}

/** The rows of a section: what is explained, and the text beside it in the lines that it takes. */
function section(title: string, rows: readonly Row[], width: number): string {
  const widest = Math.max(...rows.map(([first]) => Number(displayWidth(first))));
  const first = Math.min(widest, MAX_FIRST) + MARGIN.length;
  const rest = Math.max(width - first - MARGIN.length, MIN_TEXT);
  const lines = rows.flatMap(([name, text]) => {
    const own = Number(displayWidth(name));
    const start = `${MARGIN}${name}${" ".repeat(Math.max(first - own, 0))}`;
    const [head = "", ...more] = text === "" ? [] : wrap(text, i64(rest)).split("\n");
    const indented = more.map((line) => `${MARGIN}${" ".repeat(first)}${line}`);
    return own > MAX_FIRST
      ? [
          start.trimEnd(),
          ...(head === "" ? [] : [`${MARGIN}${" ".repeat(first)}${head}`]),
          ...indented,
        ]
      : [`${start}${head}`.trimEnd(), ...indented];
  });
  return `${title}:\n${lines.join("\n")}`;
}

/** What a field does, with what takes its place when it is left out. */
function explained(field: Field): string {
  const value = field.default;
  const notes = [
    ...(field.required === true ? ["required"] : []),
    ...(
      value === undefined
        ? []
        : [`default: ${typeof value === "string" ? value : JSON.stringify(value)}`]
    ),
    ...(field.env === undefined ? [] : [`environment: ${field.env}`]),
  ];
  const note = notes.length === 0 ? "" : `(${notes.join(", ")})`;
  return [field.description ?? "", note].filter((part) => part !== "").join(" ");
}

function optionRow({ name, field }: NamedField): Row {
  const short = field.short === undefined ? "    " : `-${field.short}, `;
  const value = field.type === "boolean" ? "" : ` <${typeName(field)}>`;
  return [`${short}--${name}${value}`, explained(field)];
}

/** An argument in the line of usage. */
function placeOf({ name, field }: NamedField): string {
  const shown = field.type === "string[]" ? `${name}...` : name;
  return field.required === true ? `<${shown}>` : `[${shown}]`;
}

/** The line of usage of the last command of `path`. */
export function usage(path: readonly AnyCommand[]): string {
  const command = path.at(-1);
  if (command === undefined) {
    return "";
  }
  const parts = [
    ...path.map((one) => one.name),
    ...(command.subcommands.length === 0 ? [] : [command.runs ? "[command]" : "<command>"]),
    "[options]",
    ...command.args.map(placeOf),
  ];
  return `Usage: ${parts.join(" ")}`;
}

/** The help of the last command of `path`. */
export function helpOf(path: readonly AnyCommand[]): string {
  const [root, command] = [path[0], path.at(-1)];
  if (root === undefined || command === undefined) {
    return "";
  }
  const width = widthOf();
  const own = command.options.map(optionRow);
  const has = (name: string): boolean => command.options.some((option) => option.name === name);
  const usesH = command.options.some(({ field }) => field.short === "h");
  const options: Row[] = [
    ...own,
    ...(has("help") ? [] : [[`${usesH ? "    " : "-h, "}--help`, "Show this help."] as const]),
    ...(
      has("version") || root.version === undefined
        ? []
        : [["    --version", "Show the version."] as const]
    ),
  ];
  const parts = [
    wrap(command.description, i64(width)),
    usage(path),
    ...(
      command.subcommands.length === 0
        ? []
        : [
            section(
              "Commands",
              command.subcommands.map((sub) => [sub.name, sub.description] as const),
              width,
            ),
          ]
    ),
    ...(
      command.args.length === 0
        ? []
        : [
            section(
              "Arguments",
              command.args.map((arg) => [placeOf(arg), explained(arg.field)] as const),
              width,
            ),
          ]
    ),
    section("Options", options, width),
  ];
  return `${parts.filter((part) => part !== "").join("\n\n")}\n`;
}
