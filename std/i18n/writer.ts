// The text of a message in a locale, for the server and for the browser.

import { placeholderError } from "./errors.ts";
import { categoryOf, formatDigits } from "./formatters.ts";
import { OTHER, type Part } from "./pattern.ts";

export type Variable = string | number | i64 | u64 | bigint | boolean | null | undefined | object;

/** How a date of a placeholder is written; null when `value` is no date. */
type Dated = (value: Variable, locale: string, options: Intl.DateTimeFormatOptions) =>
  | string
  | null;

const PERCENT_STYLES = ["percent", "::percent"];
const CURRENCY = "::currency/";

/** The placeholders of a call. */
export class Variables {
  readonly #names: readonly string[];
  readonly #values: readonly Variable[];

  constructor(names: readonly string[], values: readonly Variable[]) {
    this.#names = names;
    this.#values = values;
  }

  of(name: string): Variable {
    const at = this.#names.indexOf(name);
    if (at < 0) {
      throw placeholderError(name, "a value");
    }
    return this.#values[at];
  }

  /** The number of a placeholder, and its digits, which may be more than a `number` holds. */
  number(name: string): { readonly value: number; readonly digits: string } {
    const value = this.of(name);
    if (typeof value === "number" || typeof value === "bigint") {
      return { value: Number(value), digits: `${value}` };
    }
    throw placeholderError(name, "a number");
  }
}

function optionsOf(style: string): Intl.NumberFormatOptions {
  if (style === "") {
    return {};
  }
  if (style === "integer") {
    return { maximumFractionDigits: 0 };
  }
  if (PERCENT_STYLES.includes(style)) {
    return { style: "percent" };
  }
  if (style.startsWith(CURRENCY)) {
    return { style: "currency", currency: style.slice(CURRENCY.length) };
  }
  return { notation: "compact", compactDisplay: style.endsWith("long") ? "long" : "short" };
}

function dateOptionsOf(kind: "date" | "time", style: string): Intl.DateTimeFormatOptions {
  const length = style === "short" || style === "long" || style === "full" ? style : "medium";
  return kind === "date" ? { dateStyle: length } : { timeStyle: length };
}

/** Writes messages in a locale. */
export class Writer {
  constructor(
    private readonly variables: Variables,
    private readonly locale: string,
    private readonly dated: Dated,
  ) {}

  /** `nearest` is the number of the nearest plural. */
  text(parts: readonly Part[], nearest: number): string {
    let out = "";
    for (const part of parts) {
      out += this.part(part, nearest);
    }
    return out;
  }

  private part(part: Part, nearest: number): string {
    switch (part.kind) {
      case "text":
        return part.text;
      case "value":
        return this.value(part.name);
      case "count":
        return formatDigits(nearest, `${nearest}`, this.locale, {});
      case "number":
        return this.number(part.name, part.style);
      case "date":
      case "time":
        return this.date(part.name, dateOptionsOf(part.kind, part.style));
      case "select": {
        const chosen = part.cases.get(`${this.variables.of(part.name)}`) ?? part.cases.get(OTHER);
        return this.text(chosen ?? [], nearest);
      }
      case "plural":
      case "selectordinal": {
        const given = this.variables.number(part.name).value;
        const left = given - part.offset;
        const type = part.kind === "plural" ? "cardinal" : "ordinal";
        const chosen =
          part.cases.get(`=${given}`) ??
          part.cases.get(categoryOf(left, this.locale, type)) ??
          part.cases.get(OTHER);
        return this.text(chosen ?? [], left);
      }
    }
  }

  private number(name: string, style: string): string {
    const { value, digits } = this.variables.number(name);
    return formatDigits(value, digits, this.locale, optionsOf(style));
  }

  private value(name: string): string {
    const value = this.variables.of(name);
    if (typeof value === "number" || typeof value === "bigint") {
      return this.number(name, "");
    }
    return `${value}`;
  }

  private date(name: string, options: Intl.DateTimeFormatOptions): string {
    const text = this.dated(this.variables.of(name), this.locale, options);
    if (text === null) {
      throw placeholderError(name, "a date");
    }
    return text;
  }
}
