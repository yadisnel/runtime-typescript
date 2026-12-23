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
/** The graphemes of a text, or its words and what is between them. */
export declare function textSegments(text: string, words: boolean): string[];
/** A word in title case, by the rules of a locale or of none when `tag` is empty. */
export declare function textTitle(word: string, tag: string): string;
/** A text with the characters of each reference of HTML in its place. */
export declare function textUnescape(text: string): string;
/** The cells of a terminal that a text takes. */
export declare function textWidth(text: string): number;
