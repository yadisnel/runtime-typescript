// `rt:i18n` in the browser: what an island gets when it imports it (`contracts/client-runtime.md`).
import { keyError } from "../../i18n/errors.ts";
import {
  categoryOf,
  formatDigits,
  formatInstant,
  formatItems,
  type ListType,
  nameOf,
  type NameType,
  orderOf,
  type PluralCategory,
} from "../../i18n/formatters.ts";
import { lookup } from "../../i18n/negotiate.ts";
import { type Part, partsOf } from "../../i18n/pattern.ts";
import { type Objects, type Variable, Variables, Writer } from "../../i18n/writer.ts";
import { own } from "./signals.ts";
import { addTexts, BASE, LANGUAGE, type Languages, languagesOf } from "./texts.ts";
import { usual } from "./usual.ts";

export { negotiate } from "../../i18n/negotiate.ts";

type Tree = { readonly [key: string]: string | Tree };

const NONE: object = {};
/** The parts of each text that was written once. */
const read = new Map<string, readonly Part[]>();

function partsOfText(text: string): readonly Part[] {
  const known = read.get(text);
  if (known !== undefined) {
    return known;
  }
  const parts = partsOf(text);
  read.set(text, parts);
  return parts;
}

const OBJECTS: Objects = {
  date(value: Variable, locale: string, options: Intl.DateTimeFormatOptions): string | null {
    return value instanceof Date ? formatInstant(value.getTime(), locale, options) : null;
  },
  number: () => null,
};

/** The texts of `tree` by their path. */
function textsOf(tree: Tree, before: string = ""): Record<string, string> {
  const texts: Record<string, string> = {};
  for (const [name, value] of Object.entries(tree)) {
    if (typeof value === "string") {
      texts[before + name] = value;
    } else if (typeof value === "object" && value !== null) {
      Object.assign(texts, textsOf(value, `${before}${name}.`));
    }
  }
  return texts;
}

export class Messages {
  readonly #languages: Languages;

  constructor(languages: Languages) {
    this.#languages = languages;
  }

  /** The locale of the translation nearest to another one, or `BASE`. */
  #nearest(locale: string): string {
    const translations = [...this.#languages.keys()].filter((one) => one !== BASE);
    return lookup(locale, translations) ?? BASE;
  }

  t(key: string, vars: object = NONE, locale: string = usual): string {
    const nearest = this.#nearest(locale);
    const translated = nearest === BASE ? undefined : this.#languages.get(nearest)?.get(key);
    const text = translated ?? this.#languages.get(BASE)?.get(key);
    if (text === undefined) {
      throw keyError(key);
    }
    const variables = new Variables(Object.keys(vars), Object.values(vars) as Variable[]);
    // The texts of the base locale are in the language of the project.
    const language = translated === undefined ? usual : nearest;
    return new Writer(variables, locale, language, OBJECTS).text(partsOfText(text));
  }

  has(key: string, locale: string): boolean {
    return this.#languages.get(this.#nearest(locale))?.has(key) ?? false;
  }
}

/** `base` is the name of messages whose texts come with the islands, or their tree when the build does not know it all. */
export function defineMessages(base: string | Tree, translations: Tree = {}): Messages {
  if (typeof base === "string") {
    return new Messages(languagesOf(base));
  }
  const languages: Languages = new Map();
  addTexts(languages, BASE, textsOf(base));
  for (const [locale, tree] of Object.entries(translations)) {
    if (typeof tree === "object") {
      addTexts(languages, locale, textsOf(tree));
    }
  }
  return new Messages(languages);
}

/** The texts in the language of the page of an island. */
export function useT(messages: Messages): (key: string, vars?: object) => string {
  const tag = own().given(LANGUAGE);
  const language = typeof tag === "string" && tag !== "" ? tag : usual;
  return (key, vars) => messages.t(key, vars, language);
}

export function locale(): string {
  return usual;
}

export function formatNumber(
  n: number | bigint,
  options: Intl.NumberFormatOptions & { locale?: string } = {},
): string {
  return formatDigits(Number(n), `${n}`, options.locale ?? usual, options);
}

export function formatDate(
  d: Date,
  options: Intl.DateTimeFormatOptions & { locale?: string } = {},
): string {
  return formatInstant(d.getTime(), options.locale ?? usual, options);
}

export function formatList(
  items: readonly string[],
  options: { locale?: string; type?: ListType } = {},
): string {
  return formatItems(items, options.locale ?? usual, options.type ?? "conjunction");
}

export function plural(n: number | bigint, tag: string = usual): PluralCategory {
  return categoryOf(Number(n), tag, "cardinal");
}

export function displayName(code: string, type: NameType, tag: string = usual): string {
  return nameOf(code, type, tag);
}

export function compare(a: string, b: string, tag: string = usual): i32 {
  return orderOf(a, b, tag);
}
