// The messages of an application (049 FR-001 to FR-003): a tree of texts in the base locale, and its translations.

import { PlainDate, Timestamp, ZonedDateTime } from "rt:time";

import { keysOf, shownOf } from "../text/native.ts";
import { keyError, placeholderError } from "./errors.ts";
import { categoryOf, formatDate, formatDigits, formatNumber, type Moment } from "./format.ts";
import { lookup } from "./negotiate.ts";
import { OTHER, type Part, partsOf } from "./pattern.ts";
import { currentLocale } from "./request.ts";

/** Texts by their key, or other trees. */
export type MessageTree<M> = {
  readonly [K in keyof M]: M[K] extends string ? string : MessageTree<M[K]>;
};
/** A tree that may lack some of the texts. */
export type DeepPartial<M> = {
  readonly [K in keyof M]?: M[K] extends string ? string : DeepPartial<M[K]>;
};
/** The path of a text of `M`, with a point between its keys. */
export type KeyOf<M> = { [K in keyof M & string]: M[K] extends string ? K : `${K}.${KeyOf<M[K]>}` }[
  & keyof M
  & string];
/** What the placeholders of the text of `K` take. The compiler checks it against the text itself. */
export type VarsOf<M, K extends KeyOf<M>> = object;

type Variable = string | number | i64 | u64 | bigint | boolean | null | undefined | object;

const PERCENT_STYLES = ["percent", "::percent"];
const CURRENCY = "::currency/";

/** The placeholders of a call. */
class Variables {
  readonly #names: readonly string[];
  readonly #values: readonly Variable[];

  constructor(given: object | undefined) {
    this.#names = given === undefined ? [] : keysOf(given);
    this.#values = given === undefined ? [] : shownOf<object, Variable>(given);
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

function dateIn(kind: "date" | "time", style: string, value: Moment, locale: string): string {
  const length = style === "short" || style === "long" || style === "full" ? style : "medium";
  return formatDate(
    value,
    kind === "date" ? { locale, dateStyle: length } : { locale, timeStyle: length },
  );
}

/** The text of a message in a locale. */
class Writer {
  constructor(private readonly variables: Variables, private readonly locale: string) {}

  /** `count` is the number of the nearest plural. */
  text(parts: readonly Part[], count: number): string {
    let out = "";
    for (const part of parts) {
      out += this.part(part, count);
    }
    return out;
  }

  private part(part: Part, count: number): string {
    switch (part.kind) {
      case "text":
        return part.text;
      case "value":
        return this.value(part.name);
      case "count":
        return formatNumber(count, { locale: this.locale });
      case "number":
        return this.number(part.name, part.style);
      case "date":
      case "time":
        return dateIn(part.kind, part.style, this.moment(part.name), this.locale);
      case "select": {
        const chosen = part.cases.get(`${this.variables.of(part.name)}`) ?? part.cases.get(OTHER);
        return this.text(chosen ?? [], count);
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

  private moment(name: string): Moment {
    const value = this.variables.of(name);
    if (
      value instanceof Date ||
      value instanceof Timestamp ||
      value instanceof ZonedDateTime ||
      value instanceof PlainDate
    ) {
      return value;
    }
    throw placeholderError(name, "a date");
  }
}

/** The texts of a tree by their path, and what each one has once it is read. */
class Table {
  readonly #texts = new Map<string, string>();
  readonly #read = new Map<string, readonly Part[]>();

  constructor(tree: object) {
    this.#add("", tree);
  }

  #add(before: string, tree: object): void {
    const values = shownOf<object, Variable>(tree);
    for (const [at, name] of keysOf(tree).entries()) {
      const value = values[at];
      const path = `${before}${name}`;
      if (typeof value === "string") {
        this.#texts.set(path, value);
      } else if (typeof value === "object" && value !== null) {
        this.#add(`${path}.`, value);
      }
    }
  }

  has(key: string): boolean {
    return this.#texts.has(key);
  }

  parts(key: string): readonly Part[] | undefined {
    const known = this.#read.get(key);
    if (known !== undefined) {
      return known;
    }
    const text = this.#texts.get(key);
    if (text === undefined) {
      return undefined;
    }
    const parts = partsOf(text);
    this.#read.set(key, parts);
    return parts;
  }
}

/**
 * The texts of an application, from which you ask for those of a language.
 * @example
 * ```ts
 * const messages = defineMessages({ hello: "Hello {name}" }, { es: { hello: "Hola {name}" } });
 * console.log(messages.t("hello", { name: "Ada" }, "es")); // Hola Ada
 * ```
 */
export class Messages<M> {
  readonly #base: Table;
  readonly #tables = new Map<string, Table>();
  readonly #locales: readonly string[];

  private constructor(base: M & object, translations: ReadonlyMap<string, object>) {
    this.#base = new Table(base);
    for (const [locale, tree] of translations) {
      this.#tables.set(locale, new Table(tree));
    }
    this.#locales = [...this.#tables.keys()];
  }

  static of<M>(base: M & object, translations: ReadonlyMap<string, object>): Messages<M> {
    return new Messages<M>(base, translations);
  }

  /** The table of the translation nearest to a locale; none when it is the base. */
  #tableOf(locale: string): Table | undefined {
    const found = this.#tables.get(locale);
    if (found !== undefined) {
      return found;
    }
    const nearest = lookup(locale, this.#locales);
    return nearest === undefined ? undefined : this.#tables.get(nearest);
  }

  t<K extends KeyOf<M>>(key: K, vars?: VarsOf<M, K>, locale: string = currentLocale()): string {
    const parts = this.#tableOf(locale)?.parts(key) ?? this.#base.parts(key);
    if (parts === undefined) {
      throw keyError(key);
    }
    return new Writer(new Variables(vars), locale).text(parts, 0);
  }

  has(key: string, locale: string): boolean {
    return this.#tableOf(locale)?.has(key) ?? this.#base.has(key);
  }
}

/**
 * The texts of an application in each of its languages, checked against one of them.
 * @example
 * ```ts
 * const messages = defineMessages(
 *   { cart: { items: "{n, plural, one {# item} other {# items}}" } },
 *   { es: { cart: { items: "{n, plural, one {# artículo} other {# artículos}}" } } },
 * );
 * console.log(messages.t("cart.items", { n: 2 }, "es")); // 2 artículos
 * ```
 */
export function defineMessages<M extends MessageTree<M>, L extends string>(
  base: M,
  translations: Record<L, DeepPartial<M>>,
): Messages<M> {
  const trees = new Map<string, object>();
  const values = shownOf<object, Variable>(translations);
  for (const [at, locale] of keysOf(translations).entries()) {
    const tree = values[at];
    if (typeof tree === "object" && tree !== null) {
      trees.set(locale, tree);
    }
  }
  return Messages.of<M>(base, trees);
}
