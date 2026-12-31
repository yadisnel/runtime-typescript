// The language of the page of an island, and the file with its texts in that language.
import { lookup } from "../i18n/negotiate.ts";
import type { Ctx } from "../web/context.ts";

let languageOf = (_ctx: Ctx | null): string => "";

/** Sets the function that says the language of the page of a request. `rt:i18n` calls it when a program uses it. */
export function followLanguage(of: (ctx: Ctx | null) => string): void {
  languageOf = of;
}

/** The files with the texts of an island: the one of the base locale, and the one of each translation. */
export class TextFiles {
  readonly #base: string;
  readonly #locales: readonly string[];
  readonly #files: readonly string[];

  /** `parts` has the file of the base locale, and then each locale with its file. */
  constructor(parts: readonly string[]) {
    const [base = "", ...translations] = parts;
    this.#base = base;
    this.#locales = translations.filter((_, at) => at % 2 === 0);
    this.#files = translations.filter((_, at) => at % 2 === 1);
  }

  /** The language of the page of `ctx`, and the file that has the texts in it. */
  of(ctx: Ctx | null): [language: string, file: string] {
    const language = languageOf(ctx);
    const found = lookup(language, this.#locales);
    const file = found === undefined ? undefined : this.#files[this.#locales.indexOf(found)];
    return [language, file ?? this.#base];
  }
}
