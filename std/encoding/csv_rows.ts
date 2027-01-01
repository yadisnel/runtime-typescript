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

/** The next field has not started. */
const BEFORE: i32 = 0;
/** The field has no quotes. */
const BARE: i32 = 1;
/** The text is inside the quotes of the field. */
const QUOTED: i32 = 2;
/** The field had its last quote. */
const CLOSED: i32 = 3;

/** What the reader needs more text for. */
const UNKNOWN = -1;

function isLineEnd(unit: number): boolean {
  return unit === CR || unit === LF;
}

/** The place of the first character from `at` on that is no space nor tab. */
function afterSpaces(text: string, at: number): number {
  let end = at;
  while (text.charAt(end) === " " || text.charAt(end) === "\t") {
    end += 1;
  }
  return end;
}

/**
 * Reads the rows of a text that may come in parts. It keeps what it has of a row whose end is in the next part, so no
 * character is read again with each one.
 */
export class RowReader {
  readonly #form: Form;
  #fields: string[] = [];
  #bare: boolean[] = [];
  /** The place of the row and that of the first quote of its last field, in the whole text. */
  #start = 0;
  #quote = 0;
  #state: i32 = BEFORE;
  /** What the last parts had of the field. */
  #read: string[] = [];
  #isOpen = false;
  #left = 0;

  constructor(form: Form) {
    this.#form = form;
  }

  /** Whether there is a row that has not ended. */
  get isOpen(): boolean {
    return this.#isOpen;
  }

  /** After a row that has not ended, the first character of the part that the next one has to start with. */
  get left(): number {
    return this.#left;
  }

  /**
   * The row of `part` at `at`. When the text is not whole, it is `null` if the row reaches the last character: what
   * follows may be of the same field or of the same end of line.
   */
  row(part: Part, at: number, isWhole: boolean): Row | null {
    const { text, before } = part;
    if (!this.#isOpen) {
      this.#isOpen = true;
      this.#start = before + at;
    }
    let place = at;
    for (;;) {
      const end = this.#field(part, place, isWhole);
      if (end === UNKNOWN) {
        return null;
      }
      if (end < text.length && text.charAt(end) === this.#form.delimiter) {
        place = end + 1;
        continue;
      }
      const isPair = text.charCodeAt(end) === CR && text.charCodeAt(end + 1) === LF;
      return this.#ended(Math.min(end + (isPair ? 2 : 1), text.length));
    }
  }

  #ended(end: number): Row {
    const fields = this.#fields;
    const bare = this.#bare;
    this.#fields = [];
    this.#bare = [];
    this.#isOpen = false;
    const isBlank = fields.length === 1 && bare[0] === true && fields[0] === "";
    return { fields, bare, start: this.#start, end, isBlank };
  }

  /** Reads the field that is open, or the one that starts at `at`: the place after it. */
  #field(part: Part, at: number, isWhole: boolean): number {
    let place = at;
    if (this.#state === BEFORE) {
      const { delimiter, quote, trim } = this.#form;
      place = trim && delimiter !== "\t" ? afterSpaces(part.text, at) : at;
      if (place === part.text.length && !isWhole) {
        return this.#wait(place);
      }
      const isQuoted = part.text.charAt(place) === quote;
      this.#state = isQuoted ? QUOTED : BARE;
      this.#quote = part.before + place;
      place += isQuoted ? 1 : 0;
    }
    if (this.#state === BARE) {
      return this.#bareFrom(part, place, isWhole);
    }
    if (this.#state === QUOTED) {
      place = this.#quotedFrom(part, place, isWhole);
    }
    return place === UNKNOWN ? UNKNOWN : this.#afterQuote(part, place, isWhole);
  }

  /** Leaves the row open: the next part starts with the character at `place` of this one. */
  #wait(place: number): number {
    this.#left = place;
    return UNKNOWN;
  }

  /** Whether more text may change what the character at `at` is: the end of the text, or half of an end of line. */
  #isLast(text: string, at: number, isWhole: boolean): boolean {
    return !isWhole &&
      (at === text.length || (at + 1 === text.length && text.charCodeAt(at) === CR));
  }

  /** The end of a field without quotes: the delimiter, the end of the line or the end of the text. */
  #bareFrom({ text, before }: Part, at: number, isWhole: boolean): number {
    const separator = this.#form.delimiter.charCodeAt(0);
    const mark = this.#form.quote.charCodeAt(0);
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
    const piece = text.slice(at, end);
    if (this.#isLast(text, end, isWhole)) {
      this.#read.push(piece);
      return this.#wait(end);
    }
    this.#add(piece, true);
    return end;
  }

  /** The place after the last quote of a field, whose text goes on at `at`. */
  #quotedFrom({ text }: Part, at: number, isWhole: boolean): number {
    const { quote } = this.#form;
    let field = "";
    let from = at;
    for (;;) {
      const close = text.indexOf(quote, from);
      if (close < 0 && isWhole) {
        throw malformed(`The quote at position ${this.#quote} is not closed`, "ERR_CSV");
      }
      const end = close < 0 ? text.length : close;
      field += text.slice(from, end);
      if (!isWhole && end + 1 >= text.length) {
        this.#read.push(field);
        return this.#wait(end);
      }
      if (text.charAt(end + 1) !== quote) {
        this.#read.push(field);
        this.#state = CLOSED;
        return end + 1;
      }
      field += quote;
      from = end + 2;
    }
  }

  /** The end of a field whose last quote is before `at`. */
  #afterQuote({ text, before }: Part, at: number, isWhole: boolean): number {
    const { delimiter, trim } = this.#form;
    const end = trim ? afterSpaces(text, at) : at;
    if (this.#isLast(text, end, isWhole)) {
      return this.#wait(end);
    }
    if (end < text.length && text.charAt(end) !== delimiter && !isLineEnd(text.charCodeAt(end))) {
      throw malformed(`Text after the quote of a field at position ${before + end}`, "ERR_CSV");
    }
    this.#add("", false);
    return end;
  }

  /** Ends the field with `piece` after what was read of it. */
  #add(piece: string, isBare: boolean): void {
    const read = this.#read;
    const field = read.length === 0 ? piece : `${read.join("")}${piece}`;
    this.#fields.push(isBare && this.#form.trim ? field.trim() : field);
    this.#bare.push(isBare);
    this.#state = BEFORE;
    if (read.length > 0) {
      this.#read = [];
    }
  }
}
