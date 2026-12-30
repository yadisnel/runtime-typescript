// `Response`.
import { Body, type BodySource, bodyOf, Message } from "./body.ts";
import { Headers } from "./headers.ts";
import type { Fields } from "./native.ts";
import { ReadableStream } from "./readable.ts";
import { URL } from "./url.ts";

const OK = 200;
const SWITCHING = 101;
const FOUND = 302;
const LAST = 599;
const REDIRECTS = [301, FOUND, 303, 307, 308];
/** The statuses whose response never has a body. */
const WITHOUT_BODY = [101, 103, 204, 205, 304];
const JSON_TYPE = "application/json";

export interface ResponseParts {
  status?: number;
  statusText?: string;
  headers?: [string, string][] | Fields | Headers;
}

/** What a server answers. */
interface Received {
  readonly status: number;
  readonly statusText: string;
  readonly headers: Headers;
}

function statusOf(given: number): number {
  const status = Math.trunc(given);
  if (!(status >= OK && status <= LAST)) {
    throw new RangeError(`The status ${given} is not between ${OK} and ${LAST}`);
  }
  return status;
}

/** A tab, or a character of a header that is no control one. */
function isReasonCode(code: number): boolean {
  return code === 0x09 || (code >= 0x20 && code <= 0xff && code !== 0x7f);
}

function reasonOf(given: string): string {
  for (let place = 0; place < given.length; place += 1) {
    if (!isReasonCode(given.charCodeAt(place))) {
      throw new TypeError("The text of a status has a character that no header has");
    }
  }
  return given;
}

/**
 * An answer of HTTP.
 * @example
 * ```ts
 * const response = Response.json({ name: "Ada" }, { status: 201 });
 * console.log(response.status); // 201
 * console.log(await response.text()); // {"name":"Ada"}
 * ```
 */
export class Response extends Message {
  override readonly headers: Headers;
  #status: number;
  #type: ResponseType = "default";
  #statusText: string;
  #redirected = false;
  #url = "";
  /** What goes on once the server has the answer. */
  #start: (() => void) | undefined = undefined;

  constructor(body?: BodySource | null, init: ResponseParts = {}) {
    super();
    this.#status = statusOf(init.status ?? OK);
    this.#statusText = reasonOf(init.statusText ?? "");
    this.headers = new Headers(init.headers);
    this.body$ = bodyOf(body, this.headers);
    if (this.body$.isPresent && WITHOUT_BODY.includes(this.#status)) {
      throw new TypeError(`A response with the status ${this.#status} has no body`);
    }
  }

  get [Symbol.toStringTag](): string {
    return "Response";
  }

  static error(): Response {
    const response = new Response();
    response.#status = 0;
    response.#type = "error";
    response.headers.fix$();
    return response;
  }

  static json<T>(value: T, init: ResponseParts = {}): Response {
    const text: string | undefined = JSON.stringify(value);
    if (text === undefined) {
      throw new TypeError("The value has no form in JSON");
    }
    const headers = new Headers(init.headers);
    if (!headers.has("content-type")) {
      headers.set("content-type", JSON_TYPE);
    }
    return new Response(text, { ...init, headers });
  }

  static redirect(url: string | URL, status: number = FOUND): Response {
    const { href } = new URL(url);
    if (!REDIRECTS.includes(status)) {
      throw new RangeError(`The status ${status} is not one of a redirect`);
    }
    const response = new Response(null, { status, headers: [["location", href]] });
    response.headers.fix$();
    return response;
  }

  /** The answer that a server gave to a request that ended at `url`, by a redirect when it began at `first`. */
  static received$(answer: Received, body: Body, url: URL, first?: URL): Response {
    const response = new Response(null, { statusText: answer.statusText, headers: answer.headers });
    response.body$ = body;
    response.#status = answer.status;
    response.#type = first === undefined || first.origin === url.origin ? "basic" : "cors";
    response.#redirected = first !== undefined;
    const { hash, href } = url;
    response.#url = href.slice(0, href.length - hash.length);
    response.headers.fix$();
    return response;
  }

  /** The answer that changes the connection to the protocol at `place`, for which `start` begins to work. */
  static switched$(headers: [string, string][], place: number, start: () => void): Response {
    const response = new Response(null, { headers });
    response.#status = SWITCHING;
    response.body$ = new Body(null, undefined, {
      place,
      length: 0,
      open: () => new ReadableStream(),
    });
    response.#start = start;
    return response;
  }

  /** Says that the server has the answer. */
  started$(): void {
    this.#start?.();
  }

  get ok(): boolean {
    return this.#status >= OK && this.#status < 300;
  }

  get redirected(): boolean {
    return this.#redirected;
  }

  get status(): number {
    return this.#status;
  }

  get statusText(): string {
    return this.#statusText;
  }

  get type(): ResponseType {
    return this.#type;
  }

  get url(): string {
    return this.#url;
  }

  clone(): Response {
    const body = this.body$.copy();
    const copy = new Response(null, {
      status: OK,
      statusText: this.#statusText,
      headers: this.headers,
    });
    copy.body$ = body;
    copy.#status = this.#status;
    copy.#type = this.#type;
    copy.#redirected = this.#redirected;
    copy.#url = this.#url;
    if (this.headers.isFixed$) {
      copy.headers.fix$();
    }
    return copy;
  }
}
