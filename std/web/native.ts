// What the web standards ask of the runtime (021), and what the validators that the router and `rt:validate` share ask of the
// compiler (048). No program imports this file.

/** What the library calls `Record<string, string>`: an object whose properties are the names. */
export type Fields = Exclude<HeadersInit, [string, string][] | Headers>;

/** The text of the URL that `text` is, from the URL `base` when it has one; empty when it is no URL. */
export declare function urlParse(text: string, base: string, hasBase: boolean): string;
/** The two ends of each part of a URL in its own text, in the order of the constants of `url.ts`. */
export declare function urlPlaces(href: string): number[];
/** The text of a URL with `value` in one of its parts. */
export declare function urlSet(href: string, part: number, value: string): string;
export declare function urlOrigin(href: string): string;
/** The names and the values of a form, one after the other. */
export declare function formPairs(text: string): string[];
export declare function formText(pairs: readonly string[]): string;

export declare function wholeOf(value: number): i64;
export declare function numberOf(value: i64): number;
/** The address of the operations of a request in `crates/rt-std-http`. */
export declare function requestModule(): i64;
/** The number of the request that the server has just given. */
export declare function requestTaken(): number;
/** A part of a request, by the constants of `serve.ts`. The body is given once. */
export declare function requestPart(id: number, part: number): string;
/** The names and the values of the headers of a request, one after the other. */
export declare function requestHeaders(id: number): string[];
export declare function requestHasBody(id: number): boolean;
/** Answers a request; `headers` has the names and the values, one after the other. */
export declare function requestAnswer(
  id: number,
  status: number,
  reason: string,
  headers: readonly string[],
  body: string,
): void;
/**
 * Ends a request with an error: the client gets a problem with the status, the headers and `detail`, unless this is empty.
 * `stack` goes to the log; an error that is only of the client has none.
 */
export declare function requestFail(
  id: number,
  status: number,
  detail: string,
  headers: readonly string[],
  stack: string,
): void;

/** Runs the refinement `name` of the program: `null` for a value that it accepts, and a message for another. */
export type Refine = (name: string, value: unknown) => string | null;

/** Whether a value is a `T`. It stops at the first problem. */
export declare function isValid<T>(value: unknown, refine: Refine): boolean;
/** Adds to `parts` five texts for each problem: path, code, what was expected, the kind of the value and a message. */
export declare function issuesOf<T>(value: unknown, parts: string[], refine: Refine): void;
/** The `T` that a value is, once `isValid` said yes. */
export declare function madeOf<T>(value: unknown, refine: Refine): T;
/**
 * The `T` that some texts are, or `null` after adding its problems to `parts` as `issuesOf` does. `texts` gives the text of
 * a name, or an array when it has several; `number`, the number of a text; and `whole`, its integer of so many bits, which
 * are negative for a type without a sign.
 */
export declare function fromTexts<T>(
  texts: (name: string) => unknown,
  number: (text: string) => number | null,
  whole: (text: string, bits: i32) => i64 | null,
  parts: string[],
  refine: Refine,
): T | null;
/** The names of the properties of `T` that are neither optional nor `undefined`. */
export declare function requiredKeys<T>(): string[];

/** The `T` whose properties have what `value` gives for their names, as it is. */
export declare function fromValues<T>(value: (name: string) => unknown): T;

export declare function addOrNull<T>(a: T, b: T): T | null;
export declare function subOrNull<T>(a: T, b: T): T | null;
export declare function mulOrNull<T>(a: T, b: T): T | null;
/** The low bits of an integer as another integer. */
export declare function wrapped<S, T>(value: S): T;
