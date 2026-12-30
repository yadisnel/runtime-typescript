// The rows of a CSV text (RFC 4180, section 2). A line may end in CRLF, in LF or in CR.

import type { Form } from "./csv_cells.ts";
import { malformed } from "./errors.ts";

/** A text, or the part of one that is read so far. */
export interface Part {
  readonly text: string;
  /** How many characters of the whole text come before it. */
  readonly before: number;
}

/** A row of a text. */
export interface Row {
  readonly fields: string[];
  /** Whether each field had no quotes. */
  readonly bare: boolean[];
  /** Its place in the whole text. */
  readonly start: number;
  /** The place of the row after it, in its part. */
  readonly end: number;
  /** Whether it is a line with nothing. */
  readonly isBlank: boolean;
}

const CR = 0x0d;
const LF = 0x0a;

/** A field and the place after it. */
interface Field {
  readonly text: string;
  readonly isBare: boolean;
  readonly end: number;
}

function isLineEnd(unit: number): boolean {
  return unit === CR || unit === LF;
}

/** The field at `at` without quotes: up to the delimiter, the end of the line or the end of the text. */
function bareAt({ text, before }: Part, at: number, { delimiter, quote, trim }: Form): Field {
  const separator = delimiter.charCodeAt(0);
  const mark = quote.charCodeAt(0);
  let end = at;
  while (end < text.length) {
    const unit = text.charCodeAt(end);
    if (unit === separator || isLineEnd(unit)) {
      break;
    }
    if (unit === mark) {
      throw malformed(
        `A quote inside a field without quotes at position ${before + end}`,
        "ERR_CSV",
      );
    }
    end += 1;
  }
  const field = text.slice(at, end);
  return { text: trim ? field.trim() : field, isBare: true, end };
}

/** The place of the first character from `at` on that is no space nor tab. */
function afterSpaces(text: string, at: number): number {
  let end = at;
  while (text.charAt(end) === " " || text.charAt(end) === "\t") {
    end += 1;
  }
  return end;
}

/** The field whose quote is at `at`, or `null` when the text ends before the other one. */
function quotedAt({ text, before }: Part, at: number, { delimiter, quote, trim }: Form):
  | Field
  | null {
  let field = "";
  let from = at + 1;
  for (;;) {
    const close = text.indexOf(quote, from);
    if (close < 0) {
      return null;
    }
    field += text.slice(from, close);
    if (text.charAt(close + 1) !== quote) {
      const end = trim ? afterSpaces(text, close + 1) : close + 1;
      if (end < text.length && text.charAt(end) !== delimiter && !isLineEnd(text.charCodeAt(end))) {
        throw malformed(`Text after the quote of a field at position ${before + end}`, "ERR_CSV");
      }
      return { text: field, isBare: false, end };
    }
    field += quote;
    from = close + 2;
  }
}

function fieldAt(part: Part, at: number, form: Form): Field | null {
  const { text } = part;
  const start = form.trim && form.delimiter !== "\t" ? afterSpaces(text, at) : at;
  return text.charAt(start) === form.quote ? quotedAt(part, start, form) : bareAt(part, at, form);
}

/**
 * The row of `part` at `at`. When the text is not whole, it is `null` if the row reaches the last character: what follows
 * may be of the same field or of the same end of line.
 */
export function rowAt(part: Part, at: number, form: Form, isWhole: boolean): Row | null {
  const { text, before } = part;
  const fields: string[] = [];
  const bare: boolean[] = [];
  let place = at;
  for (;;) {
    const field = fieldAt(part, place, form);
    if (field === null) {
      if (isWhole) {
        throw malformed(
          `The quote at position ${before + text.indexOf(form.quote, place)} is not closed`,
          "ERR_CSV",
        );
      }
      return null;
    }
    fields.push(field.text);
    bare.push(field.isBare);
    if (field.end < text.length && text.charAt(field.end) === form.delimiter) {
      place = field.end + 1;
      continue;
    }
    const isPair = text.charCodeAt(field.end) === CR && text.charCodeAt(field.end + 1) === LF;
    const end = Math.min(field.end + (isPair ? 2 : 1), text.length);
    if (!isWhole && (end === text.length && !isPair && text.charCodeAt(field.end) !== LF)) {
      return null;
    }
    const isBlank = fields.length === 1 && field.isBare && field.text === "";
    return { fields, bare, start: before + at, end, isBlank };
  }
}
