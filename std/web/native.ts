// What the web standards ask of the runtime (021). No program imports this file.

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

/** The number of the request that the server has just given. */
export declare function requestTaken(): number;
/** The method, the URL or the body of a request, by the constants of `serve.ts`. The body is given once. */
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
