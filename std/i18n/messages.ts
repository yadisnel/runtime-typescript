// The messages of an application: a tree of texts in the base locale, and its translations.

import { decimal } from "rt:num";
import { PlainDate, Timestamp, ZonedDateTime } from "rt:time";

import { keysOf, shownOf } from "../text/native.ts";
import { keyError } from "./errors.ts";
import { formatDate } from "./format.ts";
import { lookup } from "./negotiate.ts";
import { type Part, partsOf } from "./pattern.ts";
import { currentLocale } from "./request.ts";
import { type Objects, type Variable, Variables, Writer } from "./writer.ts";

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

function variablesOf(given: object | undefined): Variables {
  return given === undefined
    ? new Variables([], [])
    : new Variables(keysOf(given), shownOf<object, Variable>(given));
}

const OBJECTS: Objects = {
  date(value: Variable, locale: string, options: Intl.DateTimeFormatOptions): string | null {
    if (
      value instanceof Date ||
      value instanceof Timestamp ||
      value instanceof ZonedDateTime ||
      value instanceof PlainDate
    ) {
      return formatDate(value, { ...options, locale });
    }
    return null;
  },
  number(value: Variable, locale: string, options: Intl.NumberFormatOptions): string | null {
    return value instanceof decimal ? value.format(locale, options) : null;
  },
};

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

  /** The locale of the translation nearest to another one; none when it is the base. */
  #nearest(locale: string): string | undefined {
    return this.#tables.has(locale) ? locale : lookup(locale, this.#locales);
  }

  #tableOf(nearest: string | undefined): Table | undefined {
    return nearest === undefined ? undefined : this.#tables.get(nearest);
  }

  t<K extends KeyOf<M>>(key: K, vars?: VarsOf<M, K>, locale: string = currentLocale()): string {
    const nearest = this.#nearest(locale);
    const translated = this.#tableOf(nearest)?.parts(key);
    const parts = translated ?? this.#base.parts(key);
    if (parts === undefined) {
      throw keyError(key);
    }
    // The texts of the base locale are in the language of the project.
    const language = translated === undefined ? currentLocale() : nearest ?? locale;
    return new Writer(variablesOf(vars), locale, language, OBJECTS).text(parts);
  }

  has(key: string, locale: string): boolean {
    return this.#tableOf(this.#nearest(locale))?.has(key) ?? this.#base.has(key);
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
