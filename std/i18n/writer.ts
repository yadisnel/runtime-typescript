// The text of a message in a locale, for the server and for the browser.

import { placeholderError } from "./errors.ts";
import { categoryOf, formatDigits } from "./formatters.ts";
import { OTHER, type Part } from "./pattern.ts";

export type Variable = string | number | i64 | u64 | bigint | boolean | null | undefined | object;

/** How the server and the browser write the objects that they know: each one gives null for another value. */
export interface Objects {
  date(value: Variable, locale: string, options: Intl.DateTimeFormatOptions): string | null;
  number(value: Variable, locale: string, options: Intl.NumberFormatOptions): string | null;
}

/** A number, and its digits, which may be more than a `number` holds. */
interface Counted {
  readonly value: number;
  readonly digits: string;
}

const NO_PLURAL: Counted = { value: 0, digits: "0" };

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

  number(name: string): Counted {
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
  /** `language` is that of the texts, whose plurals it says. */
  constructor(
    private readonly variables: Variables,
    private readonly locale: string,
    private readonly language: string,
    private readonly objects: Objects,
  ) {}

  /** `nearest` is the number of the nearest plural. */
  text(parts: readonly Part[], nearest: Counted = NO_PLURAL): string {
    let out = "";
    for (const part of parts) {
      out += this.part(part, nearest);
    }
    return out;
  }

  private part(part: Part, nearest: Counted): string {
    switch (part.kind) {
      case "text":
        return part.text;
      case "value":
        return this.value(part.name);
      case "count":
        return formatDigits(nearest.value, nearest.digits, this.locale, {});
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
        const given = this.variables.number(part.name);
        const value = given.value - part.offset;
        const left = part.offset === 0 ? given : { value, digits: `${value}` };
        const type = part.kind === "plural" ? "cardinal" : "ordinal";
        const chosen =
          part.cases.get(`=${given.digits}`) ??
          part.cases.get(categoryOf(value, this.language, type)) ??
          part.cases.get(OTHER);
        return this.text(chosen ?? [], left);
      }
    }
  }

  private number(name: string, style: string): string {
    const options = optionsOf(style);
    const text = this.objects.number(this.variables.of(name), this.locale, options);
    if (text !== null) {
      return text;
    }
    const { value, digits } = this.variables.number(name);
    return formatDigits(value, digits, this.locale, options);
  }

  private value(name: string): string {
    const value = this.variables.of(name);
    if (typeof value === "number" || typeof value === "bigint") {
      return this.number(name, "");
    }
    return this.objects.number(value, this.locale, {}) ?? `${value}`;
  }

  private date(name: string, options: Intl.DateTimeFormatOptions): string {
    const text = this.objects.date(this.variables.of(name), this.locale, options);
    if (text === null) {
      throw placeholderError(name, "a date");
    }
    return text;
  }
}
