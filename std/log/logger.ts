// `Logger`: a level that is off costs the comparison of two numbers.

import { current } from "../trace/span.ts";
import { state } from "./config.ts";
import { countDropped } from "./dropped.ts";
import { type Entry, formatted } from "./format.ts";
import { valuesOf } from "./json.ts";
import {
  DEBUG,
  ERROR,
  FATAL,
  Gate,
  INFO,
  type LogLevel,
  TRACE,
  WARN,
  levelAt,
  placeOf,
} from "./levels.ts";
import {
  coreId,
  logFatal,
  logWrite,
  numberOf,
  quotientOf,
  remainderOf,
  timeNow,
} from "./native.ts";
import { masked } from "./secrets.ts";

/** The fields that go with the message of a line. */
export type LogFields = object;

/** The module of the entries of `log`. */
const ROOT = "app";
const NANOS_OF_MILLISECOND: i64 = 1_000_000;
const NANOS_OF_MICROSECOND: i64 = 1_000;
/** The files of this module in a stack, and where the place starts in a line without the name of a function. */
const OWN_FILES = "rt:log/";
const PLACE = 7;
/** The bytes of a time up to its milliseconds, without the `Z`. */
const TO_MILLISECONDS = -1;

let made: (module: string, gate: Gate, bound: ReadonlyMap<string, unknown>) => Logger;

/** The time in UTC with microseconds. */
function now(): string {
  const nanos = timeNow();
  const date = new Date(numberOf(quotientOf<i64>(nanos, NANOS_OF_MILLISECOND)));
  const rest = quotientOf<i64>(remainderOf<i64>(nanos, NANOS_OF_MILLISECOND), NANOS_OF_MICROSECOND);
  return `${date.toISOString().slice(0, TO_MILLISECONDS)}${`${rest}`.padStart(3, "0")}Z`;
}

/** The place of the call of the program: the first one of the stack that is not of this module. */
function callSite(): string | undefined {
  const lines = (new Error().stack ?? "").split("\n").filter((line) => line.startsWith("    at "));
  const own = lines.find((line) => !line.includes(OWN_FILES));
  if (own === undefined) {
    return undefined;
  }
  // The place is between brackets after the name of a function. A folder may have brackets and blanks too.
  const start = own.indexOf(" (");
  const place = start < 0 ? own.slice(PLACE) : own.slice(start + 2, -1);
  return place.slice(0, place.lastIndexOf(":"));
}

/**
 * Writes lines to the log, with the fields that you give each one.
 * @example
 * ```ts
 * const orders = logger("orders").child({ shop: "madrid" });
 * orders.warn("no stock", { sku: "a1" });
 * ```
 */
export class Logger {
  readonly #module: string;
  readonly #gate: Gate;
  /** The fields that every entry of the logger has. */
  readonly #bound: ReadonlyMap<string, unknown>;

  static {
    made = (module, gate, bound) => new Logger(module, gate, bound);
  }

  private constructor(module: string, gate: Gate, bound: ReadonlyMap<string, unknown>) {
    this.#module = module;
    this.#gate = gate;
    this.#bound = bound;
  }

  trace(message: string, fields?: LogFields): void {
    if (TRACE >= this.#gate.least) {
      this.#write(TRACE, message, fields);
    }
  }

  debug(message: string, fields?: LogFields): void {
    if (DEBUG >= this.#gate.least) {
      this.#write(DEBUG, message, fields);
    }
  }

  info(message: string, fields?: LogFields): void {
    if (INFO >= this.#gate.least) {
      this.#write(INFO, message, fields);
    }
  }

  warn(message: string, fields?: LogFields): void {
    if (WARN >= this.#gate.least) {
      this.#write(WARN, message, fields);
    }
  }

  error(message: string, fields?: LogFields): void {
    if (ERROR >= this.#gate.least) {
      this.#write(ERROR, message, fields);
    }
  }

  fatal(message: string, fields?: LogFields): void {
    logFatal(FATAL >= this.#gate.least ? this.#line(FATAL, message, fields) : "");
  }

  child(fields: LogFields, options?: { module?: string }): Logger {
    const module = options?.module;
    const gate = module === undefined ? this.#gate : state.gateOf(module);
    return made(module ?? this.#module, gate, this.#with(fields));
  }

  enabled(level: LogLevel): boolean {
    return placeOf(level) >= this.#gate.least;
  }

  withLevel(level: LogLevel): Logger {
    return made(this.#module, new Gate(placeOf(level)), this.#bound);
  }

  /** The fields of the logger with others, which win. */
  #with(fields: LogFields): ReadonlyMap<string, unknown> {
    const all = new Map<string, unknown>(this.#bound);
    const names = Object.keys(fields);
    const values = valuesOf(fields, names);
    for (const [at, name] of names.entries()) {
      all.set(name, values[at]);
    }
    return all;
  }

  #write(level: number, message: string, fields: LogFields | undefined): void {
    const { sample } = state;
    if (sample === undefined || Math.random() < sample[levelAt(level)]) {
      logWrite(this.#line(level, message, fields));
    }
  }

  #line(level: number, message: string, fields: LogFields | undefined): string {
    const all = fields === undefined ? this.#bound : this.#with(fields);
    const entry: Entry = {
      time: now(),
      level,
      message: masked(message),
      module: this.#module,
      core: coreId(),
      span: current()?.context,
      source: state.hasSource ? callSite() : undefined,
      names: [...all.keys()],
      values: [...all.values()],
    };
    return formatted(entry, state.format, state.hidden);
  }
}

/**
 * The log of a part of the application, whose level you can set by its name.
 * @example
 * ```ts
 * const payments = logger("payments");
 * payments.info("paid", { order: 7 });
 * ```
 */
export function logger(module: string): Logger {
  return made(module, state.gateOf(module), new Map());
}

/**
 * The log of the application.
 * @example
 * ```ts
 * log.info("order placed", { order: 7 });
 * ```
 */
export const log: Logger = logger(ROOT);

countDropped();
