// The messages of `rt:i18n` that the page has. A file with those that an island uses, in the language of its page, comes
// beside its module.

/** Texts by their path. */
export type Texts = Record<string, string>;
/** The texts of some messages in each language; `BASE` has those of the base locale. */
export type Languages = Map<string, Map<string, string>>;

export const BASE = "";
/** What an island gives the language of its page by. */
export const LANGUAGE: object = {};

const known = new Map<string, Languages>();

/** The languages of the messages `id`: the texts that come later go there too. */
export function languagesOf(id: string): Languages {
  let found = known.get(id);
  if (found === undefined) {
    found = new Map();
    known.set(id, found);
  }
  return found;
}

/** Adds the texts of `more` to those that `languages` has. */
export function addTexts(languages: Languages, locale: string, more: Texts): void {
  languages.set(locale, new Map([...languages.get(locale) ?? [], ...Object.entries(more)]));
}

/** Keeps the texts of a file, by the messages that they are of and their language. */
export function say(all: Record<string, Record<string, Texts>>): void {
  for (const [id, languages] of Object.entries(all)) {
    for (const [locale, texts] of Object.entries(languages)) {
      addTexts(languagesOf(id), locale, texts);
    }
  }
}
