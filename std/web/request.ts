// `Request` (021 FR-003), with the members that a server without outgoing requests has a use for.
import { Body, type BodyText, bodyOf } from "./body.ts";
import { Headers, isToken } from "./headers.ts";
import type { Fields } from "./native.ts";
import { URL } from "./url.ts";

const GET = "GET";
const HEAD = "HEAD";
/** The methods whose name counts the same in lower case. */
const NORMALIZED = ["DELETE", GET, HEAD, "OPTIONS", "POST", "PUT"];
const FORBIDDEN = ["CONNECT", "TRACE", "TRACK"];

export interface RequestParts {
  method?: string;
  headers?: [string, string][] | Fields | Headers;
  body?: BodyText | null;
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

export class Request {
  readonly method: string;
  readonly url: string;
  readonly headers: Headers;
  #body: Body;

  constructor(input: string | URL | Request, init: RequestParts = {}) {
    const from = input instanceof Request ? input : undefined;
    this.url = input instanceof Request
      ? input.url
      : urlOf(input instanceof URL ? input.href : input);
    this.method = init.method === undefined ? from?.method ?? GET : methodOf(init.method);
    this.headers = new Headers(init.headers ?? from?.headers);
    const given = init.body ?? undefined;
    const kept = from === undefined ? undefined : from.#body;
    const isKept = given === undefined && kept !== undefined && kept.isPresent;
    if ((given !== undefined || isKept) && (this.method === GET || this.method === HEAD)) {
      throw new TypeError(`A request with the method ${this.method} has no body`);
    }
    this.#body = isKept ? new Body(kept.take()) : bodyOf(given, this.headers);
  }

  get bodyUsed(): boolean {
    return this.#body.isUsed;
  }

  async text(): Promise<string> {
    return this.#body.read();
  }

  async json(): Promise<unknown> {
    return JSON.parse(this.#body.read());
  }

  clone(): Request {
    const body = this.#body.copy();
    const copy = new Request(this.url, { method: this.method, headers: this.headers });
    copy.#body = body;
    return copy;
  }
}
