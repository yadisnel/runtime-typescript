// What `rt:text` asks of the compiler and of the runtime (025). No program imports this file.

/** `tag`, when it is the tag of a locale. */
export declare function localeChecked(tag: string): string;
/** A whole number as an integer of 64 bits. */
export declare function wholeOf(value: number): i64;
/** A whole number as an integer of 32 bits. */
export declare function pointOf(value: number): i32;
export declare function numberOf(value: i64): number;
/** The names of the enumerable properties of a value, in order. */
export declare function keysOf<Self>(value: Self): string[];
/** Their values, in the same order. One that is not a `Held` gives its text. */
export declare function shownOf<Self, Held>(value: Self): Held[];
/** What a code point is in a word: 0 nothing, 1 a letter, 2 a capital, 3 a number and 4 a mark. */
export declare function textClass(point: number): number;
export declare function textFold(text: string): string;
/** The graphemes (0) of a text, or its words and what is between them (1). */
export declare function textSegments(text: string, granularity: number): string[];
/** A word in title case, by the rules of a locale or of none when `tag` is empty. */
export declare function textTitle(word: string, tag: string): string;
/** A text with the characters of each reference of HTML in its place. */
export declare function textUnescape(text: string): string;
/** The cells of a terminal that a text takes. */
export declare function textWidth(text: string): number;
/** The names of the properties of a type, in order. */
export declare function fieldsOf<Made>(): string[];
/** An object of a type with these values for its properties, in the same order. */
export declare function recordOf<Made>(values: readonly (string | undefined)[]): Made;
/** The name of each group of a pattern, empty for one without a name. */
export declare function regexNames(source: string, flags: string): string[];
/** 2 when a pattern matches somewhere in a text, and 1 when it does not. */
export declare function regexTest(source: string, flags: string, text: string): number;
/** The ends of the first `most` matches from a UTF-16 unit on and those of their groups; all when it is negative. */
export declare function regexMatches(
  source: string,
  flags: string,
  text: string,
  from: i64,
  most: i64,
): number[];
/** The ends of the first `limit` pieces of a text; all when it is negative. */
export declare function regexSplit(
  source: string,
  flags: string,
  text: string,
  limit: i64,
): number[];
/** A text with `by` in place of its first match, or of all of them. */
export declare function regexReplace(
  source: string,
  flags: string,
  text: string,
  by: string,
  from: i64,
  all: boolean,
): string;
