// Reads the source maps of the modules of the browser, which only the server has: a browser tells its errors with the lines
// of the code that it got, and who reads them wants those of the program.
// @internal

import { validate } from "../web/validated.ts";

/** The digits of a source map, by their value. */
const DIGITS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/** A digit from this one on has others after it, and this is how much each of those is worth more than the one before. */
const MORE = 32;
/** The numbers of a segment that has a place. */
const WITH_PLACE = 4;

/** What a module has of the third version of the format of source maps. */
interface SourceMap {
  /** The name of the module. */
  file: string;
  sources: string[];
  mappings: string;
}

/** A place of the program, with its line and its column from 1. */
interface Place {
  readonly file: string;
  readonly line: number;
  readonly column: number;
}

/** What comes from `place`: from the column `from` of a line, which counts from 0, to the next segment. */
interface Segment {
  readonly from: number;
  readonly place: Place;
}

/** The numbers of a segment. The last bit of each one is its sign. */
function numbersOf(segment: string): number[] {
  const numbers: number[] = [];
  let value = 0;
  let scale = 1;
  for (const char of segment) {
    const digit = DIGITS.indexOf(char);
    value += (digit % MORE) * scale;
    if (digit >= MORE) {
      scale *= MORE;
      continue;
    }
    const size = Math.floor(value / 2);
    numbers.push(value % 2 === 0 ? size : -size);
    value = 0;
    scale = 1;
  }
  return numbers;
}

/** The segments of each line of a module. Each number of a map is what it adds to the one of the segment before. */
function linesOf({ sources, mappings }: SourceMap): Segment[][] {
  let file = 0;
  let line = 1;
  let column = 1;
  return mappings.split(";").map((text) => {
    const segments: Segment[] = [];
    let from = 0;
    for (const segment of text.split(",")) {
      const numbers = numbersOf(segment);
      const [start = 0, files = 0, lines = 0, columns = 0] = numbers;
      from += start;
      if (numbers.length >= WITH_PLACE) {
        file += files;
        line += lines;
        column += columns;
        segments.push({ from, place: { file: sources[file] ?? "", line, column } });
      }
    }
    return segments;
  });
}

/** The source maps of a program, by the name of the module that the browser gets. */
export class SourceMaps {
  readonly #text: string;
  #modules: SourceMap[] | null = null;
  /** The modules that some error was of. */
  readonly #read = new Map<string, Segment[][]>();

  /** `text` is a JSON list with the map of each module. It is not read until an error comes. */
  constructor(text: string) {
    this.#text = text;
  }

  /** Where the code at a line and a column of `module`, which count from 1, was written; `null` when no map says it. */
  placeOf(module: string, line: number, column: number): Place | null {
    const segments = this.#linesOf(module)[line - 1] ?? [];
    let first = 0;
    let end = segments.length;
    while (first < end) {
      const middle = Math.floor((first + end) / 2);
      if ((segments[middle]?.from ?? 0) < column) {
        first = middle + 1;
      } else {
        end = middle;
      }
    }
    return segments[first - 1]?.place ?? null;
  }

  #linesOf(module: string): Segment[][] {
    const known = this.#read.get(module);
    if (known !== undefined) {
      return known;
    }
    this.#modules ??= validate<SourceMap[]>(JSON.parse(this.#text));
    const map = this.#modules.find((one) => one.file === module);
    if (map === undefined) {
      return [];
    }
    const lines = linesOf(map);
    this.#read.set(module, lines);
    return lines;
  }
}
