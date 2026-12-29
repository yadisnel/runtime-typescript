// `Response` (021 FR-003).
import { Body, type BodyText, bodyOf } from "./body.ts";
import { Headers } from "./headers.ts";
import type { Fields } from "./native.ts";
import { URL } from "./url.ts";

const OK = 200;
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

/** What a client got from a server. */
interface Received {
  status: number;
  reason: string;
  headers: [string, string][];
  /** `null` for an answer that has none. */
  body: string | null;
  url: string;
  isRedirected: boolean;
}

export class Response {
  readonly headers: Headers;
  #isRedirected = false;
  #url = "";
  #status: number;
  #type: ResponseType = "default";
  #statusText: string;
  #body: Body;

  constructor(body?: BodyText | null, init: ResponseParts = {}) {
    this.#status = statusOf(init.status ?? OK);
    this.#statusText = reasonOf(init.statusText ?? "");
    this.headers = new Headers(init.headers);
    this.#body = bodyOf(body, this.headers);
    if (this.#body.isPresent && WITHOUT_BODY.includes(this.#status)) {
      throw new TypeError(`A response with the status ${this.#status} has no body`);
    }
  }

  /** The response of a server to a request of this program. */
  static received$(from: Received): Response {
    const response = new Response(null, { headers: from.headers });
    response.#status = from.status;
    response.#statusText = from.reason;
    response.#body = new Body(from.body);
    response.#url = from.url;
    response.#isRedirected = from.isRedirected;
    response.#type = "basic";
    return response;
  }

  static error(): Response {
    const response = new Response();
    response.#status = 0;
    response.#type = "error";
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

  static redirect(url: string | URL, status = FOUND): Response {
    const { href } = new URL(url);
    if (!REDIRECTS.includes(status)) {
      throw new RangeError(`The status ${status} is not one of a redirect`);
    }
    return new Response(null, { status, headers: [["location", href]] });
  }

  get ok(): boolean {
    return this.#status >= OK && this.#status < 300;
  }

  get status(): number {
    return this.#status;
  }

  get redirected(): boolean {
    return this.#isRedirected;
  }

  get url(): string {
    return this.#url;
  }

  get statusText(): string {
    return this.#statusText;
  }

  get type(): ResponseType {
    return this.#type;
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

  clone(): Response {
    const copy = new Response(null, {
      status: OK,
      statusText: this.#statusText,
      headers: this.headers,
    });
    copy.#body = this.#body.copy();
    copy.#status = this.#status;
    copy.#type = this.#type;
    copy.#url = this.#url;
    copy.#isRedirected = this.#isRedirected;
    return copy;
  }
}
