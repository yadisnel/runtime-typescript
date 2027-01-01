// The three forms of an entry.

import type { SpanContext } from "../trace/context.ts";
import { ValueWriter } from "./json.ts";
import { ERROR, WARN, levelAt } from "./levels.ts";
import { masked } from "./secrets.ts";

export type LogFormat = "json" | "text" | "pretty";

export interface Entry {
  /** RFC 3339 with microseconds, in UTC. */
  readonly time: string;
  /** The place of its level. */
  readonly level: number;
  readonly message: string;
  readonly module: string;
  readonly core: i32;
  /** The span of the code that wrote it. */
  readonly span: SpanContext | undefined;
  /** The file and the line of the call, when they were asked for. */
  readonly source: string | undefined;
  readonly names: readonly string[];
  readonly values: readonly unknown[];
}

/** The names that an entry gives to what is not a field. */
const OWN: ReadonlySet<string> = new Set([
  "time",
  "level",
  "msg",
  "module",
  "core",
  "trace_id",
  "span_id",
  "source",
]);
const LEVEL_WIDTH = 5;
/** Where the hour starts in the time of an entry, and where its milliseconds end. */
const HOUR = 11;
const MILLISECONDS = 23;

const PLAIN = "\u{1b}[0m";
const DIM = "\u{1b}[2m";
const RED = "\u{1b}[31m";
const YELLOW = "\u{1b}[33m";
const GREEN = "\u{1b}[32m";

/** An entry as a line of JSON. */
/** The name of a field in JSON, which is that of nothing else in `entry`. */
function keyOf(name: string, entry: Entry): string {
  if (!OWN.has(name)) {
    return JSON.stringify(masked(name));
  }
  let key = `${name}_`;
  while (entry.names.includes(key)) {
    key += "_";
  }
  return JSON.stringify(key);
}

function json(entry: Entry, writer: ValueWriter): string {
  let line = `{"time":"${entry.time}","level":"${levelAt(entry.level)}","msg":${JSON.stringify(entry.message)}`;
  line += `,"module":${JSON.stringify(entry.module)},"core":${entry.core}`;
  if (entry.span !== undefined) {
    line += `,"trace_id":"${entry.span.traceId}","span_id":"${entry.span.spanId}"`;
  }
  if (entry.source !== undefined) {
    line += `,"source":${JSON.stringify(entry.source)}`;
  }
  for (const [at, name] of entry.names.entries()) {
    const value = entry.values[at];
    if (value !== undefined) {
      line += `,${keyOf(name, entry)}:${writer.field(name, value)}`;
    }
  }
  return `${line}}\n`;
}

/** Whether a text can go in a line of words without quotes. */
function isWord(text: string): boolean {
  return /^[^\s"=\p{Cc}]+$/u.test(text);
}

function codeOf(sign: string): string {
  return `\\u${sign.charCodeAt(0).toString(16).padStart(4, "0")}`;
}

/** A line without the signs over the ASCII ones that a terminal takes as orders, which JSON leaves as they are. */
function quiet(line: string): string {
  return line.replace(/[\u{7f}-\u{9f}]/gu, codeOf);
}

/** The stack of an error without orders for the terminal, which its message may have. */
function quietStack(stack: string): string {
  return masked(stack).replace(/[^\P{Cc}\n\t]/gu, codeOf).replaceAll("\n", "\n  ");
}

/** The message in one line: another line in it would look like another entry. */
function oneLine(message: string): string {
  return /\p{Cc}/u.test(message) ? JSON.stringify(message) : message;
}

function pair(name: string, value: string): string {
  const shown = masked(name);
  return ` ${isWord(shown) ? shown : JSON.stringify(shown)}=${value}`;
}

/** An entry as a line of words. */
function text(entry: Entry, writer: ValueWriter): string {
  const level = levelAt(entry.level).toUpperCase().padEnd(LEVEL_WIDTH);
  let line = `${entry.time} ${level} ${entry.module}: ${oneLine(entry.message)}`;
  if (entry.span !== undefined) {
    line += pair("trace_id", entry.span.traceId) + pair("span_id", entry.span.spanId);
  }
  if (entry.source !== undefined) {
    line += pair("source", entry.source);
  }
  for (const [at, name] of entry.names.entries()) {
    const value = entry.values[at];
    if (value !== undefined) {
      const written = writer.field(name, value);
      line += pair(
        name,
        typeof value === "string" && isWord(value) ? written.slice(1, -1) : written,
      );
    }
  }
  return `${quiet(line)}\n`;
}

/** An entry for a terminal: with colours, and the stacks of the errors in lines of their own. */
function pretty(entry: Entry, writer: ValueWriter): string {
  const colour = entry.level >= ERROR ? RED : entry.level === WARN ? YELLOW : GREEN;
  const level = levelAt(entry.level).toUpperCase().padEnd(LEVEL_WIDTH);
  let line = `${DIM}${entry.time.slice(HOUR, MILLISECONDS)}${PLAIN} ${colour}${level}${PLAIN} ${oneLine(entry.message)}`;
  let stacks = "";
  if (entry.source !== undefined) {
    line += `${DIM}${pair("source", entry.source)}${PLAIN}`;
  }
  for (const [at, name] of entry.names.entries()) {
    const value = entry.values[at];
    const written = value === undefined ? "" : writer.field(name, value);
    if (value instanceof Error && written.startsWith("{")) {
      line += `${DIM}${pair(name, JSON.stringify(masked(value.message)))}${PLAIN}`;
      stacks += `  ${quietStack(value.stack ?? value.name)}\n`;
    } else if (value !== undefined) {
      const isShort = typeof value === "string" && isWord(value);
      line += `${DIM}${pair(name, isShort ? written.slice(1, -1) : written)}${PLAIN}`;
    }
  }
  return `${quiet(line)}\n${stacks}`;
}

/** The text of an entry, which ends with the end of its line. */
export function formatted(entry: Entry, format: LogFormat, hidden: ReadonlySet<string>): string {
  const writer = new ValueWriter(hidden);
  switch (format) {
    case "json":
      return json(entry, writer);
    case "text":
      return text(entry, writer);
    case "pretty":
      return pretty(entry, writer);
  }
}
