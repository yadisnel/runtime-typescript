// How the log of a core writes. Each core has its own state, and all of them write to one
// output. `RT_LOG` goes before `configureLog`, and `configureLog` before the table `log` of `rt.toml`.

import { badNumber, badOutput } from "./errors.ts";
import type { LogFormat } from "./format.ts";
import { Gate, type LogLevel, type Levels, parseLevels } from "./levels.ts";
import { logChange, logOpen, programSetting } from "./native.ts";

/** The names of fields that are never shown. */
const SECRETS = ["password", "token", "authorization", "cookie", "secret"];
/** The bytes of a file before it is replaced, and the old files that stay, when `rotate` does not say them. */
const MAX_BYTES: i64 = 104_857_600;
const KEPT: i32 = 5;
/** In place of the bytes: the output stays as it is when a core has chosen one already. */
const UNLESS_CHOSEN: i64 = -1;
const LEVELS: readonly LogLevel[] = ["trace", "debug", "info", "warn", "error", "fatal"];

interface LogRotation {
  maxBytes?: i64;
  keep?: i32;
}

interface LogFile {
  file: string;
  rotate?: LogRotation;
}

interface LogOptions {
  format?: LogFormat;
  level?: string;
  output?: "stdout" | "stderr" | LogFile;
  redact?: string[];
  sample?: Record<LogLevel, f64>;
  includeSource?: boolean;
}

function formatOf(name: string): LogFormat {
  return name === "text" || name === "pretty" ? name : "json";
}

/** The format of `rt.toml`, or else the one for a terminal in a development build. */
function formatNow(): LogFormat {
  const isDevelopment = programSetting("build.mode") === "development";
  return formatOf(programSetting("log.format") || (isDevelopment ? "pretty" : "json"));
}

function open(output: string, isFile: boolean, maxBytes: i64, keep: i32): void {
  const problem = logOpen(output, isFile, maxBytes, keep);
  if (problem !== "") {
    throw badOutput(output, problem);
  }
}

class State {
  format: LogFormat = formatNow();
  hidden: ReadonlySet<string> = new Set([
    ...SECRETS,
    ...programSetting("log.redact").toLowerCase().split(",").filter((name) => name !== ""),
  ]);
  sample: Record<LogLevel, f64> | undefined = undefined;
  hasSource = false;
  #levels: Levels = parseLevels(programSetting("RT_LOG") || programSetting("log.level") || "info");
  readonly #gates = new Map<string, Gate>();

  /** The gate of the loggers of a module, which follows the levels of the program. */
  gateOf(module: string): Gate {
    const own = this.#gates.get(module);
    if (own !== undefined) {
      return own;
    }
    const gate = new Gate(this.#levels.leastOf(module));
    this.#gates.set(module, gate);
    return gate;
  }

  setLevels(levels: Levels): void {
    this.#levels = levels;
    for (const [module, gate] of this.#gates) {
      gate.least = levels.leastOf(module);
    }
  }
}

export const state = new State();

const OUTPUT = programSetting("log.output");
if (OUTPUT !== "") {
  const isFile = OUTPUT !== "stdout" && OUTPUT !== "stderr";
  open(OUTPUT, isFile, UNLESS_CHOSEN, 0);
}

function checkSample(sample: Record<LogLevel, f64>): void {
  for (const share of Object.values(sample)) {
    if (!(share >= 0 && share <= 1)) {
      throw badNumber("The part of the entries that `sample` keeps goes from 0 to 1");
    }
  }
}

function openFile(output: LogFile): void {
  const { rotate } = output;
  if (rotate === undefined) {
    open(output.file, true, 0, 0);
    return;
  }
  const maxBytes = rotate.maxBytes ?? MAX_BYTES;
  const keep = rotate.keep ?? KEPT;
  if (maxBytes < 1 || keep < 0) {
    throw badNumber("`maxBytes` is at least 1, and `keep` at least 0");
  }
  open(output.file, true, maxBytes, keep);
}

/** The options for the entries that the runtime writes itself, such as the ones of the requests: lines `name=value`. */
function changesOf({ format, sample, redact }: LogOptions, level: string | undefined): string[] {
  const changes: string[] = [];
  if (format !== undefined) {
    changes.push(`format=${format}`);
  }
  if (level !== undefined) {
    changes.push(`level=${level}`);
  }
  if (sample !== undefined) {
    changes.push(`sample=${LEVELS.map((name) => sample[name]).join(",")}`);
  }
  if (redact !== undefined) {
    changes.push(`redact=${[...state.hidden].join(",")}`);
  }
  return changes;
}

/**
 * What the options do not say stays as it was. Nothing changes when one of them is wrong.
 * @example
 * ```ts
 * configureLog({ level: "info", redact: ["password", "token"] });
 * ```
 */
export function configureLog(options: LogOptions): void {
  const levels = options.level === undefined ? undefined : parseLevels(options.level);
  if (options.sample !== undefined) {
    checkSample(options.sample);
  }
  if (typeof options.output === "string") {
    open(options.output, false, 0, 0);
  } else if (options.output !== undefined) {
    openFile(options.output);
  }
  const isFree = programSetting("RT_LOG") === "";
  if (levels !== undefined && isFree) {
    state.setLevels(levels);
  }
  state.format = options.format ?? state.format;
  state.sample = options.sample ?? state.sample;
  state.hasSource = options.includeSource ?? state.hasSource;
  if (options.redact !== undefined) {
    state.hidden = new Set([...SECRETS, ...options.redact.map((name) => name.toLowerCase())]);
  }
  const changes = changesOf(options, isFree ? options.level : undefined);
  if (changes.length > 0) {
    logChange(changes.join("\n"));
  }
}
