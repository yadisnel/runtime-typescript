import { numberOf, wholeOf } from "./native.ts";

/** What has a text: a primitive, or an object with its `toString`. */
export type Formattable =
  | string
  | number
  | i64
  | u64
  | bigint
  | boolean
  | null
  | undefined
  | object;

/** The first code points that take two, three and four bytes. */
const TWO_BYTES = 0x80;
const THREE_BYTES = 0x800;
const FOUR_BYTES = 0x10000;

/** The text of a value. */
export function textOf(value: Formattable): string {
  return typeof value === "object" && value !== null ? value.toString() : `${value}`;
}

function bytesOf(point: number): i64 {
  return point < TWO_BYTES ? 1 : point < THREE_BYTES ? 2 : point < FOUR_BYTES ? 3 : 4;
}

/**
 * A text made of parts, which are joined once.
 * @example
 * ```ts
 * const text = new StringBuilder();
 * text.append("total: ").append(3).appendLine();
 * console.log(text.toString().trim()); // total: 3
 * ```
 */
export class StringBuilder {
  private parts: string[] = [];
  private units: i64 = 0;

  /** The parts grow on their own: `_capacity` is what the caller expects. */
  constructor(_capacity?: i64) {}

  /** How many UTF-16 units the text has. */
  get length(): i64 {
    return this.units;
  }

  /** How many bytes the text has in UTF-8. */
  get byteLength(): i64 {
    let bytes: i64 = 0;
    for (const part of this.toString()) {
      bytes += bytesOf(part.codePointAt(0) ?? 0);
    }
    return bytes;
  }

  append(s: Formattable): this {
    const text = typeof s === "string" ? s : textOf(s);
    this.parts.push(text);
    this.units += wholeOf(text.length);
    return this;
  }

  appendLine(s: string = ""): this {
    return this.append(s).append("\n");
  }

  appendChar(codePoint: i32): this {
    return this.append(String.fromCodePoint(numberOf(codePoint)));
  }

  clear(): void {
    this.parts = [];
    this.units = 0;
  }

  toString(): string {
    if (this.parts.length > 1) {
      this.parts = [this.parts.join("")];
    }
    return this.parts[0] ?? "";
  }
}
