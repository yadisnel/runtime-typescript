// The messages of ICU MessageFormat 1 (049 FR-003). The compiler reads those it knows with `rt-std-text::message`, which
// gives the same errors.

import { patternError } from "./errors.ts";

/** A part of a message. */
export type Part =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "value"; readonly name: string }
  | /** The number of the nearest plural, less its offset. */
    { readonly kind: "count" }
  | { readonly kind: "number" | "date" | "time"; readonly name: string; readonly style: string }
  | {
      readonly kind: "plural" | "selectordinal";
      readonly name: string;
      readonly offset: number;
      readonly cases: ReadonlyMap<string, readonly Part[]>;
    }
  | {
      readonly kind: "select";
      readonly name: string;
      readonly cases: ReadonlyMap<string, readonly Part[]>;
    };

export const OTHER = "other";
const QUOTE = "'";
const OPEN = "{";
const CLOSE = "}";
const COUNT = "#";
const OFFSET = "offset:";
const CATEGORIES = ["zero", "one", "two", "few", "many", OTHER];
const NUMBER_STYLES = ["", "integer", "percent", "::percent", "::compact-short", "::compact-long"];
const CURRENCY = /^::currency\/[A-Z]{3}$/;
const DATE_STYLES = ["", "short", "medium", "long", "full"];
const EXACT = /^=\d+$/;
const SPACE = /\s/;
const NAME_END = /[\s{},'#]/;
const DIGITS = /^\d+$/;

class PatternReader {
  readonly #text: string;
  #at = 0;

  constructor(text: string) {
    this.#text = text;
  }

  /** The parts up to the end of the message, or up to the brace that closes a case. */
  parts(isCase: boolean, inPlural: boolean): Part[] {
    const parts: Part[] = [];
    let text = "";
    const flush = (): void => {
      if (text !== "") {
        parts.push({ kind: "text", text });
        text = "";
      }
    };
    while (this.#at < this.#text.length) {
      const unit = this.#text.charAt(this.#at);
      if (unit === CLOSE) {
        if (!isCase) {
          throw patternError(`The brace at ${this.#at} closes nothing`);
        }
        break;
      }
      if (unit === QUOTE) {
        text += this.#quoted(inPlural);
      } else if (unit === OPEN) {
        flush();
        parts.push(this.#argument());
      } else if (unit === COUNT && inPlural) {
        flush();
        parts.push({ kind: "count" });
        this.#at += 1;
      } else {
        text += unit;
        this.#at += 1;
      }
    }
    flush();
    return parts;
  }

  /** The text that an apostrophe starts: itself, or what is up to the next one when it is before a character of the syntax. */
  #quoted(inPlural: boolean): string {
    const next = this.#text.charAt(this.#at + 1);
    if (next === QUOTE) {
      this.#at += 2;
      return QUOTE;
    }
    this.#at += 1;
    if (next !== OPEN && next !== CLOSE && !(next === COUNT && inPlural)) {
      return QUOTE;
    }
    let text = "";
    while (this.#at < this.#text.length) {
      const unit = this.#text.charAt(this.#at);
      this.#at += 1;
      if (unit !== QUOTE) {
        text += unit;
      } else if (this.#text.charAt(this.#at) === QUOTE) {
        text += QUOTE;
        this.#at += 1;
      } else {
        break;
      }
    }
    return text;
  }

  #argument(): Part {
    const start = this.#at;
    this.#at += 1;
    const name = this.#name();
    if (name === "") {
      throw patternError(`The brace at ${start} has no name after it`);
    }
    if (this.#eat(CLOSE)) {
      return { kind: "value", name };
    }
    this.#expect(",", start);
    const kind = this.#name();
    switch (kind) {
      case "number":
      case "date":
      case "time":
        return { kind, name, style: this.#style(kind, start) };
      case "plural":
      case "selectordinal": {
        this.#expect(",", start);
        const offset = this.#offset();
        return { kind, name, offset, cases: this.#cases(start, true) };
      }
      case "select":
        this.#expect(",", start);
        return { kind, name, cases: this.#cases(start, false) };
      default:
        throw patternError(`\`${kind}\` is not a type of a placeholder`);
    }
  }

  #style(kind: string, start: number): string {
    if (this.#eat(CLOSE)) {
      return "";
    }
    this.#expect(",", start);
    const end = this.#text.indexOf(CLOSE, this.#at);
    if (end < 0) {
      throw patternError(`The brace at ${start} is not closed`);
    }
    const style = this.#text.slice(this.#at, end).trim();
    const isKnown = kind === "number"
      ? NUMBER_STYLES.includes(style) || CURRENCY.test(style)
      : DATE_STYLES.includes(style);
    if (style === "" || !isKnown) {
      throw patternError(`\`${style}\` is not a style of \`${kind}\``);
    }
    this.#at = end + 1;
    return style;
  }

  #offset(): number {
    this.#space();
    if (!this.#text.startsWith(OFFSET, this.#at)) {
      return 0;
    }
    this.#at += OFFSET.length;
    const digits = this.#name();
    if (!DIGITS.test(digits)) {
      throw patternError(`\`${digits}\` is not the offset of a plural`);
    }
    return Number(digits);
  }

  /** The cases of a plural or of a select, with the brace that closes it. */
  #cases(start: number, isPlural: boolean): Map<string, readonly Part[]> {
    const cases = new Map<string, readonly Part[]>();
    while (!this.#eat(CLOSE)) {
      const name = this.#name();
      if (name === "" && this.#at >= this.#text.length) {
        throw patternError(`The brace at ${start} is not closed`);
      }
      if (name === "" || (isPlural && !CATEGORIES.includes(name) && !EXACT.test(name))) {
        throw patternError(`\`${name}\` is not a case of the placeholder at ${start}`);
      }
      if (cases.has(name)) {
        throw patternError(`The case \`${name}\` is there twice`);
      }
      this.#expect(OPEN, start);
      cases.set(name, this.parts(true, isPlural));
      this.#expect(CLOSE, start);
    }
    if (!cases.has(OTHER)) {
      throw patternError(`The placeholder at ${start} has no case \`${OTHER}\``);
    }
    return cases;
  }

  #space(): void {
    while (this.#at < this.#text.length && SPACE.test(this.#text.charAt(this.#at))) {
      this.#at += 1;
    }
  }

  /** The next word, which may be empty, with the space around it. */
  #name(): string {
    this.#space();
    const from = this.#at;
    while (this.#at < this.#text.length && !NAME_END.test(this.#text.charAt(this.#at))) {
      this.#at += 1;
    }
    const name = this.#text.slice(from, this.#at);
    this.#space();
    return name;
  }

  #eat(unit: string): boolean {
    this.#space();
    if (this.#text.charAt(this.#at) !== unit) {
      return false;
    }
    this.#at += 1;
    return true;
  }

  /** `#cases` reads the space of a message in a case: only the brace that opens it goes through here. */
  #expect(unit: string, start: number): void {
    if (this.#text.charAt(this.#at) !== unit) {
      throw patternError(
        this.#at < this.#text.length
          ? `The placeholder at ${start} has no \`${unit}\` at ${this.#at}`
          : `The brace at ${start} is not closed`,
      );
    }
    this.#at += 1;
  }
}

/** The parts of `text`. */
export function partsOf(text: string): readonly Part[] {
  return new PatternReader(text).parts(false, false);
}
