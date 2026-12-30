// The stand-in of the functions of the compiler and of the runtime for `rt:text` (020 FR-003). The groups of a `Regex` come
// from a type, which is gone from the program that runs here, and the width in cells and the references of HTML come from
// tables that Node does not have: those functions have none.

// The classes of `textClass`.
const [NOTHING, LETTER, CAPITAL, DIGIT, MARK] = [0, 1, 2, 3, 4];
/** The capital of these letters is only for the start of a word. */
const DIGRAPHS = ["Ǆǅǆ", "Ǉǈǉ", "Ǌǋǌ", "Ǳǲǳ"];

export function numberOf(value: number): number {
  return Number(value);
}

export function wholeOf(value: number): number {
  return Math.trunc(value);
}

export function pointOf(value: number): number {
  return Math.trunc(value);
}

export function keysOf(value: object): string[] {
  return Object.keys(value);
}

export function shownOf(value: object): unknown[] {
  return Object.values(value);
}

export function localeChecked(tag: string): string {
  return new Intl.Locale(tag).toString();
}

export function textClass(point: number): number {
  const letter = String.fromCodePoint(point);
  if (/\p{Lu}|\p{Lt}/u.test(letter)) {
    return CAPITAL;
  }
  if (/\p{L}/u.test(letter)) {
    return LETTER;
  }
  if (/\p{N}/u.test(letter)) {
    return DIGIT;
  }
  return /\p{M}/u.test(letter) ? MARK : NOTHING;
}

export function textSegments(text: string, granularity: number): string[] {
  const segmenter = new Intl.Segmenter("en", { granularity: granularity === 0 ? "grapheme" : "word" });
  return Array.from(segmenter.segment(text), ({ segment }) => segment);
}

/** The capital of a letter for the start of a word: `Ss` for `ß`. */
function titleOf(letter: string, locale: string): string {
  const forms = DIGRAPHS.find((forms) => forms.includes(letter));
  if (forms !== undefined) {
    return forms.charAt(1);
  }
  const [first = "", ...rest] = letter.toLocaleUpperCase(locale);
  return first + rest.join("").toLowerCase();
}

export function textTitle(word: string, tag: string): string {
  const locale = tag === "" ? "und" : tag;
  const start = word.search(/\p{L}/u);
  if (start < 0) {
    return word;
  }
  const letter = String.fromCodePoint(word.codePointAt(start) ?? 0);
  const rest = word.slice(start + letter.length).toLocaleLowerCase(locale);
  return word.slice(0, start) + titleOf(letter, locale) + rest;
}
