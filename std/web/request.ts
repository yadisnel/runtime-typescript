// `Request`.
import { AbortSignal } from "./abort.ts";
import { type BodySource, bodyOf, Message } from "./body.ts";
import { Headers, isToken } from "./headers.ts";
import type { Fields } from "./native.ts";
import { ReadableStream } from "./readable.ts";
import { URL } from "./url.ts";

const GET = "GET";
const HEAD = "HEAD";
/** The methods whose name counts the same in lower case. */
const NORMALIZED = ["DELETE", GET, HEAD, "OPTIONS", "POST", "PUT"];
const FORBIDDEN = ["CONNECT", "TRACE", "TRACK"];
/** The referrer of a request that says none: the page that makes it. */
const CLIENT = "about:client";

/** The part of a `CookieJar` of `rt:http` that a request needs. */
export interface RequestJar {
  get(url: string): readonly { readonly name: string; readonly value: string }[];
  set(url: string, setCookie: string): void;
}

export interface RequestParts {
  body?: BodySource | null;
  cache?: RequestCache;
  credentials?: RequestCredentials;
  headers?: [string, string][] | Fields | Headers;
  integrity?: string;
  /** Where `fetch` keeps the cookies of the servers. Without it they are lost. */
  jar?: RequestJar;
  keepalive?: boolean;
  method?: string;
  mode?: RequestMode;
  priority?: RequestPriority;
  redirect?: RequestRedirect;
  referrer?: string;
  referrerPolicy?: ReferrerPolicy;
  signal?: AbortSignal | null;
  window?: null;
}

function methodOf(given: string): string {
  if (!isToken(given)) {
    throw new TypeError(`'${given}' is not a valid HTTP method`);
  }
  const upper = given.toUpperCase();
  if (FORBIDDEN.includes(upper)) {
    throw new TypeError(`'${given}' is a method that no request may have`);
  }
  return NORMALIZED.includes(upper) ? upper : given;
}

function urlOf(text: string): string {
  const url = new URL(text);
  if (url.username !== "" || url.password !== "") {
    throw new TypeError(`The URL of a request has no credentials: ${url.origin}`);
  }
  return url.href;
}

function referrerOf(given: string): string {
  return given === "" || given === CLIENT ? given : new URL(given).href;
}

/** The signal of a request: aborted when `given` is. */
function signalOf(given: AbortSignal | null | undefined): AbortSignal {
  return AbortSignal.any(given === null || given === undefined ? [] : [given]);
}

/**
 * A request of HTTP.
 * @example
 * ```ts
 * const request = new Request("https://example.com/users", { method: "POST", body: "Ada" });
 * console.log(request.method); // POST
 * console.log(await request.text()); // Ada
 * ```
 */
export class Request extends Message {
  override readonly headers: Headers;
  readonly cache: RequestCache;
  readonly credentials: RequestCredentials;
  readonly destination: RequestDestination = "";
  readonly integrity: string;
  readonly keepalive: boolean;
  readonly method: string;
  readonly mode: RequestMode;
  readonly redirect: RequestRedirect;
  readonly referrer: string;
  readonly referrerPolicy: ReferrerPolicy;
  readonly signal: AbortSignal;
  readonly url: string;

  constructor(input: string | URL | Request, init: RequestParts = {}) {
    super();
    const from = input instanceof Request ? input : undefined;
    this.url = input instanceof Request
      ? input.url
      : urlOf(input instanceof URL ? input.href : input);
    if (init.mode === "navigate") {
      throw new TypeError("No program makes a request with the mode 'navigate'");
    }
    this.mode = init.mode ?? from?.mode ?? "cors";
    this.cache = init.cache ?? from?.cache ?? "default";
    if (this.cache === "only-if-cached" && this.mode !== "same-origin") {
      throw new TypeError("The cache 'only-if-cached' goes with the mode 'same-origin'");
    }
    this.credentials = init.credentials ?? from?.credentials ?? "same-origin";
    this.integrity = init.integrity ?? from?.integrity ?? "";
    this.keepalive = init.keepalive ?? from?.keepalive ?? false;
    this.redirect = init.redirect ?? from?.redirect ?? "follow";
    this.referrer = init.referrer === undefined
      ? from?.referrer ?? CLIENT
      : referrerOf(init.referrer);
    this.referrerPolicy = init.referrerPolicy ?? from?.referrerPolicy ?? "";
    this.method = init.method === undefined ? from?.method ?? GET : methodOf(init.method);
    this.signal = signalOf(init.signal === undefined ? from?.signal : init.signal);
    this.headers = new Headers(init.headers ?? from?.headers);
    this.#take(init.body ?? undefined, from);
  }

  get [Symbol.toStringTag](): string {
    return "Request";
  }

  clone(): Request {
    const body = this.body$.copy();
    const { cache, credentials, headers, integrity, keepalive } = this;
    const { method, mode, redirect, referrer, referrerPolicy, signal } = this;
    const copy = new Request(this.url, {
      cache,
      credentials,
      headers,
      integrity,
      keepalive,
      method,
      mode,
      redirect,
      referrer,
      referrerPolicy,
      signal,
    });
    copy.body$ = body;
    return copy;
  }

  /** Takes the body `given`, or else that of `from`, which is then read. */
  #take(given: BodySource | undefined, from: Request | undefined): void {
    const kept = given === undefined && from?.body$.isPresent === true ? from.body$ : undefined;
    if (given === undefined && kept === undefined) {
      return;
    }
    if (this.method === GET || this.method === HEAD) {
      throw new TypeError(`A request with the method ${this.method} has no body`);
    }
    if (this.keepalive && given instanceof ReadableStream) {
      throw new TypeError("A request with 'keepalive' has no stream as its body");
    }
    this.body$ = kept === undefined ? bodyOf(given, this.headers) : kept.move();
  }
}
