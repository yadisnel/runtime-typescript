// The placeholders of a template of `format`: `{argument:specifiers}`.

/** What the specifiers of a placeholder say. */
export interface Spec {
  /** What fills the width: a space when it is not given. */
  readonly fill: string;
  /** `<`, `^` or `>`; empty when it is not given. */
  readonly align: string;
  /** Whether a number that is not negative has a `+`. */
  readonly plus: boolean;
  /** Whether a number in another radix starts with `0x`, `0o` or `0b`. */
  readonly prefix: boolean;
  /** Whether zeros after the sign fill the width of a number. */
  readonly zeros: boolean;
  /** The least characters that the text has. */
  readonly width: number;
  /** The decimals of a number, or the most characters of another text; -1 when it is not given. */
  readonly precision: number;
  /** One of `KINDS`; empty when it is not given. */
  readonly kind: string;
}

const ALIGNMENTS = "<^>";
const DIGITS = "0123456789";

export const DEBUG = "?";
export const EXPONENT = "e";
/** The kinds that write a number in another radix, and the radix of each one. */
export const RADIX_KINDS = "xXob";
export const RADIXES: readonly number[] = [16, 16, 8, 2];
const KINDS = RADIX_KINDS + EXPONENT + DEBUG;

/** The error of a template that is not one, or that asks for an argument that is not given. */
export function templateError(message: string): SyntaxError {
  const error = new SyntaxError(message);
  error.code = "ERR_FORMAT";
  return error;
}

export function pointsOf(text: string): string[] {
  const out: string[] = [];
  for (const c of text) {
    out.push(c);
  }
  return out;
}

/** The number that `text` is, or -1 when it is not all digits. */
export function digitsOf(text: string): number {
  let value = text === "" ? -1 : 0;
  for (const c of text) {
    const digit = DIGITS.indexOf(c);
    if (digit < 0) {
      return -1;
    }
    value = value * DIGITS.length + digit;
  }
  return value;
}

/** Reads the specifiers of a placeholder from left to right. */
class SpecReader {
  private at = 0;

  constructor(private readonly points: readonly string[]) {}

  /** The next character, when it is one of `wanted`; empty when it is not. */
  take(wanted: string): string {
    const c = this.points[this.at];
    if (c === undefined || !wanted.includes(c)) {
      return "";
    }
    this.at += 1;
    return c;
  }

  /** The next number, or -1. */
  number(): number {
    let text = "";
    for (let digit = this.take(DIGITS); digit !== ""; digit = this.take(DIGITS)) {
      text += digit;
    }
    return digitsOf(text);
  }

  /** The character before an alignment, which fills the width. */
  fill(): string {
    const c = this.points[0];
    const align = this.points[1];
    if (c === undefined || align === undefined || !ALIGNMENTS.includes(align)) {
      return " ";
    }
    this.at += 1;
    return c;
  }

  isAtEnd(): boolean {
    return this.at === this.points.length;
  }
}

/** The specifiers that `text` has: what goes after the `:` of a placeholder. */
export function specOf(text: string): Spec {
  const reader = new SpecReader(pointsOf(text));
  const fill = reader.fill();
  const align = reader.take(ALIGNMENTS);
  const plus = reader.take("+") !== "";
  const prefix = reader.take("#") !== "";
  const zeros = reader.take("0") !== "";
  const width = Math.max(reader.number(), 0);
  const hasPrecision = reader.take(".") !== "";
  const precision = hasPrecision ? reader.number() : -1;
  const kind = reader.take(KINDS);
  if (!reader.isAtEnd() || (hasPrecision && precision < 0)) {
    throw templateError(`'${text}' is not a specifier of a format`);
  }
  return { fill, align, plus, prefix, zeros, width, precision, kind };
}
