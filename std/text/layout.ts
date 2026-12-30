import { numberOf, textSegments, textWidth } from "./native.ts";
import { GRAPHEMES } from "./unicode.ts";

/**
 * `s` when it has `maxGraphemes` or fewer, or its start and `ellipsis`, which counts.
 * @example
 * ```ts
 * console.log(shorten("a long sentence", 7)); // a long…
 * ```
 */
export function shorten(s: string, maxGraphemes: i64, ellipsis: string = "…"): string {
  const most = Math.max(numberOf(maxGraphemes), 0);
  const parts = textSegments(s, GRAPHEMES);
  if (parts.length <= most) {
    return s;
  }
  const end = textSegments(ellipsis, GRAPHEMES).slice(0, most);
  return parts.slice(0, most - end.length).join("") + end.join("");
}

/** How `wrap` starts the lines and breaks the words. */
export interface WrapOptions {
  /** What starts each line, and counts in its width. */
  indent?: string;
  /** Whether a word wider than a line is broken. It takes a line of its own when it is not given. */
  breakWords?: boolean;
}

/** The pieces of `word` that fit in `width`; one grapheme wider than that is a piece. */
function piecesOf(word: string, width: number): string[] {
  const out: string[] = [];
  let piece = "";
  for (const part of textSegments(word, GRAPHEMES)) {
    if (piece !== "" && textWidth(piece) + textWidth(part) > width) {
      out.push(piece);
      piece = "";
    }
    piece += part;
  }
  out.push(piece);
  return out;
}

/** The lines of a paragraph. */
function linesOf(paragraph: string, width: number, breaks: boolean): string[] {
  const out: string[] = [];
  let line = "";
  let used = 0;
  for (const word of paragraph.split(" ").filter((word) => word !== "")) {
    for (const [at, piece] of piecesOfWord(word, width, breaks)) {
      const cells = textWidth(piece);
      if (line !== "" && (at > 0 || used + 1 + cells > width)) {
        out.push(line);
        line = "";
      }
      used = line === "" ? cells : used + 1 + cells;
      line = line === "" ? piece : `${line} ${piece}`;
    }
  }
  out.push(line);
  return out;
}

/** The pieces of a word, each with its place in it. */
function piecesOfWord(word: string, width: number, breaks: boolean): [number, string][] {
  const pieces = breaks && textWidth(word) > width ? piecesOf(word, width) : [word];
  return pieces.map((piece, at): [number, string] => [at, piece]);
}

/**
 * `s` in lines of up to `width` cells of a terminal, broken at the spaces. The line breaks of `s` stay.
 * @example
 * ```ts
 * console.log(wrap("one two three", 7).split("\n").join("|")); // one two|three
 * ```
 */
export function wrap(s: string, width: i64, options: WrapOptions = {}): string {
  const indent = options.indent ?? "";
  const room = Math.max(numberOf(width) - textWidth(indent), 1);
  const breaks = options.breakWords ?? false;
  const out: string[] = [];
  for (const paragraph of s.split("\n")) {
    for (const line of linesOf(paragraph, room, breaks)) {
      out.push(line === "" ? "" : indent + line);
    }
  }
  return out.join("\n");
}

function isBlank(line: string): boolean {
  return line.trim() === "";
}

function marginOf(line: string): string {
  return line.slice(0, line.length - line.trimStart().length);
}

function commonStart(one: string, other: string): string {
  let end = 0;
  while (end < one.length && end < other.length && one[end] === other[end]) {
    end += 1;
  }
  return one.slice(0, end);
}

/**
 * `s` without the spaces and tabs that all its lines start with. A line of spaces alone becomes empty.
 * @example
 * ```ts
 * console.log(dedent("  one\n    two").split("\n").join("|")); // one|  two
 * ```
 */
export function dedent(s: string): string {
  const lines = s.split("\n");
  let margin: string | undefined = undefined;
  for (const line of lines) {
    if (!isBlank(line)) {
      margin = margin === undefined ? marginOf(line) : commonStart(margin, marginOf(line));
    }
  }
  const cut = (margin ?? "").length;
  return lines.map((line) => (isBlank(line) ? "" : line.slice(cut))).join("\n");
}

/**
 * `s` with `prefix` before each line that is not blank.
 * @example
 * ```ts
 * console.log(indent("one\ntwo", "> ").split("\n").join("|")); // > one|> two
 * ```
 */
export function indent(s: string, prefix: string): string {
  return s.split("\n").map((line) => (isBlank(line) ? line : prefix + line)).join("\n");
}
