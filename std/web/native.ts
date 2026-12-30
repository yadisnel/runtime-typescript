// What the web standards ask of the runtime (021), and what the validators that the router and `rt:validate` share ask of the
// compiler (048). No program imports this file.

import type { Handle } from "../lang/native.ts";

/** What the library calls `Record<string, string>`: an object whose properties are the names. */
export type Fields = Exclude<HeadersInit, [string, string][] | Headers>;

/** What a key of `rt.toml`, as `http.client.allow`, or a variable of the environment says, or an empty text. */
export declare function programSetting(name: string): string;
/** The text of the URL that `text` is, from the URL `base` when it has one; empty when it is no URL. */
export declare function urlParse(text: string, base: string, hasBase: boolean): string;
/** The two ends of each part of a URL in its own text, in the order of the constants of `url.ts`. */
export declare function urlPlaces(href: string): number[];
/** The text of a URL with `value` in one of its parts. */
export declare function urlSet(href: string, part: number, value: string): string;
/** For each part of a URL, its pattern, its regular expression, the names of its groups and whether it has its own. */
export declare function urlPattern(given: readonly string[]): string[];
/** The text of each part of a URL, or nothing. */
export declare function urlPatternInput(given: readonly string[]): string[];
export declare function urlOrigin(href: string): string;
/** The names and the values of a form, one after the other. */
export declare function formPairs(text: string): string[];
export declare function formText(pairs: readonly string[]): string;
/**
 * The parts of the form of type `kind` in the bytes from `start` to `end`: the name of each, a text that is empty when it
 * is no file, the name of the file, its type and the two ends of its value. One empty text when the body is malformed.
 */
export declare function formParts(
  bytes: Handle,
  start: number,
  end: number,
  kind: string,
): string[];

/** The number of the encoding that `label` names, or -1. */
export declare function encodingNumber(label: string): number;
export declare function encodingName(encoding: number): string;
/** The bytes of `text` in UTF-8. */
export declare function encodingSize(text: string): number;
/** The length of the characters whose bytes are the first `size` of `text` in UTF-8. */
export declare function encodingUnits(text: string, size: number): number;
/** Writes the characters of `text` that fit whole from the byte `start` to the byte `end`. Gives how many bytes. */
export declare function encodingPut(
  bytes: Handle,
  start: number,
  end: number,
  text: string,
): number;
/** The text of some bytes. `state` has what the decoder keeps, and `asked` adds up the constants of `encoding.ts`. */
export declare function encodingDecode(
  encoding: number,
  state: Handle,
  bytes: Handle,
  start: number,
  end: number,
  asked: number,
): string;
/** `atob` and `btoa`. A text with U+0100 when they do not take the one given. */
export declare function base64Read(text: string): string;
export declare function base64Write(text: string): string;

/** A new stream of the format with the number `format` in `compression.ts`. */
export declare function compressionOpen(format: number, decodes: boolean): number;
/** Gives a stream some bytes. Gives the size of what `compressionTake` has, or it negated less 1 for a bad input. */
export declare function compressionFeed(
  id: number,
  bytes: Handle,
  start: number,
  end: number,
): number;
/** The same for the end of the input. */
export declare function compressionFinish(id: number): number;
/** Fills `bytes`, which has the size that the last call gave. */
export declare function compressionTake(id: number, bytes: Handle): void;
export declare function compressionClose(id: number): void;

export declare function numberOf(value: i64): number;
/** The address of the operations of the client in `crates/rt-std-http`. */
export declare function httpClientModule(): i64;
/** The address of the operations of a request in the same crate. */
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

/** Runs an operation of `rt:crypto`. `places` has the two ends of each part of `parts`, and then the numbers. */
export declare function cryptoRun(
  operation: i32,
  parts: readonly Handle[],
  places: readonly i64[],
  out: Handle,
): void;
/** The same on another thread: `out` has the answer when the promise is settled. */
export declare function cryptoStart(
  operation: i32,
  parts: readonly Handle[],
  places: readonly i64[],
  out: Handle,
): Promise<void>;
/** A number without decimals, as an `i64`. */
export declare function wholeOf(number: number): i64;
