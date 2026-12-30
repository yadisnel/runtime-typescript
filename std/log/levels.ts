// The levels of `rt:log` (038 FR-004), and the text that says which one each module has.

import { badLevel } from "./errors.ts";

/** The levels of a line of the log, from the least important to the most serious. */
export type LogLevel = "trace" | "debug" | "info" | "warn" | "error" | "fatal";

const NAMES: readonly LogLevel[] = ["trace", "debug", "info", "warn", "error", "fatal"];
/** The word that turns the entries off. */
const NONE = "off";

/** The places of the levels, from the least to the most serious one. */
export const TRACE = 0;
export const DEBUG = 1;
export const INFO = 2;
export const WARN = 3;
export const ERROR = 4;
export const FATAL = 5;
const OFF = 6;

/** The name of the level at a place. */
export function levelAt(place: number): LogLevel {
  return NAMES[place] ?? "fatal";
}

/** The place of a level. */
export function placeOf(level: LogLevel): number {
  return NAMES.indexOf(level);
}

/** The place of a word of the text, or `undefined`. */
function placeOfWord(word: string): number | undefined {
  const name = word.trim().toLowerCase();
  const place = NAMES.findIndex((level) => level === name);
  return place >= 0 ? place : name === NONE ? OFF : undefined;
}

/** The least level that is written, in a place that the loggers of a module share. */
export class Gate {
  least: number;

  constructor(least: number) {
    this.least = least;
  }
}

/** The levels of a program: that of everything, and those of some modules. */
export class Levels {
  readonly #root: number;
  readonly #modules: ReadonlyMap<string, number>;

  constructor(root: number, modules: ReadonlyMap<string, number>) {
    this.#root = root;
    this.#modules = modules;
  }

  /** The least level of a module: that of the longest name that is the module or a folder of it. */
  leastOf(module: string): number {
    let name = module;
    while (name !== "") {
      const least = this.#modules.get(name);
      if (least !== undefined) {
        return least;
      }
      name = name.slice(0, Math.max(name.lastIndexOf("/"), 0));
    }
    return this.#root;
  }
}

/** The levels of a text such as `info,rt:sql=debug`. What the text does not say of everything is `info`. */
export function parseLevels(text: string): Levels {
  let root = INFO;
  const modules = new Map<string, number>();
  for (const part of text.split(",")) {
    const at = part.lastIndexOf("=");
    const place = placeOfWord(part.slice(at + 1));
    if (place === undefined) {
      throw badLevel(part.trim());
    }
    if (at < 0) {
      root = place;
    } else {
      modules.set(part.slice(0, at).trim(), place);
    }
  }
  return new Levels(root, modules);
}
