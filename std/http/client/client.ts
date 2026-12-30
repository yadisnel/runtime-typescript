// `httpClient` (034 FR-001, FR-004, FR-005, FR-007).
import { Bytes } from "../../bytes/bytes.ts";
import type { HashMap } from "../../collections/structures/hashmap.ts";
import { retyped } from "../../lang/native.ts";
import type { Uint8Array as Octets } from "../../lang/typed_arrays.ts";
import { waitUnless } from "../../net/aborts.ts";
import { answeredNow, doneNow, nanosOf } from "../../net/calls.ts";
import { NetError } from "../../net/errors.ts";
import { wrapped } from "../../net/native.ts";
import { Duration } from "../../time/duration.ts";
import { Instant } from "../../time/instant.ts";
import { Body } from "../../web/body.ts";
import { Headers as AnswerHeaders } from "../../web/headers.ts";
import type { Fields } from "../../web/native.ts";
import { Response as Answer } from "../../web/response.ts";
import { URL as Address } from "../../web/url.ts";
import { replacement } from "../replaced.ts";
import { CLOSE_IDLE, COUNT, clientCall } from "./calls.ts";
import { bodyOf, bodyWithin, open, type Opened, type Outgoing } from "./exchange.ts";
import { observed } from "./observed.ts";
import { type ClientOptions, newClient } from "./options.ts";
import { Attempts } from "./retry.ts";

export interface ClientRequestInit {
  headers?: [string, string][] | Fields | Headers;
  body?: string | URLSearchParams | Bytes | Uint8Array | null;
  query?: HashMap<string, string | i64 | boolean> | URLSearchParams;
  json?: unknown;
  timeout?: Duration;
  /** Ends the request with its reason, also between two attempts and while the body comes. */
  signal?: AbortSignal;
}

interface ClientStats {
  open: i32;
  idle: i32;
  requests: i64;
  reused: i64;
}

const TIMEOUT: Duration = Duration.seconds(30);
const REDIRECTS: i32 = 20;

const CONTENT_TYPE = "content-type";
const JSON_TYPE = "application/json";
const FORM = "application/x-www-form-urlencoded;charset=UTF-8";
const PLAIN_TEXT = "text/plain;charset=UTF-8";
/** The headers that go away with the body of a request. */
const OF_BODY = ["content-encoding", "content-language", "content-location", CONTENT_TYPE];
/** The headers that are only for the origin that the program asked. */
const OF_ORIGIN = ["authorization", "cookie", "proxy-authorization"];
const WITH_LOCATION = [301, 302, 303, 307, 308];

function wrong(code: string, message: string): NetError {
  return new NetError(`request ${code}: ${message}`, code, "request");
}

function givenBody(init: ClientRequestInit, headers: Headers): Bytes | null {
  const { body, json } = init;
  if (json !== undefined) {
    const text: string | undefined = JSON.stringify(json);
    if (text === undefined) {
      throw new TypeError("The value has no form in JSON");
    }
    if (!headers.has(CONTENT_TYPE)) {
      headers.set(CONTENT_TYPE, JSON_TYPE);
    }
    return Bytes.from(text);
  }
  if (body === undefined || body === null) {
    return null;
  }
  if (body instanceof Bytes) {
    return body;
  }
  if (body instanceof Uint8Array) {
    return Bytes.from(body);
  }
  if (!headers.has(CONTENT_TYPE)) {
    headers.set(CONTENT_TYPE, body instanceof URLSearchParams ? FORM : PLAIN_TEXT);
  }
  return Bytes.from(body.toString());
}

/** The request after a redirect to `location` (Fetch, section 4.4), or `null` when the answer is no redirect. */
function redirected(request: Outgoing, status: i32, location: string | null): Outgoing | null {
  if (location === null || !WITH_LOCATION.includes(status)) {
    return null;
  }
  const url = new URL(location, request.url);
  if (url.protocol !== "http:" && url.protocol !== "https:") {
    throw wrong("ERR_HTTP_REDIRECT", `the server redirects to ${url.protocol}`);
  }
  const { method } = request;
  const isPost = method === "POST" && (status === 301 || status === 302);
  const becomesGet = isPost || (status === 303 && method !== "GET" && method !== "HEAD");
  const headers = new Headers(request.headers);
  const gone = [
    ...(becomesGet ? OF_BODY : []),
    ...(url.origin === request.url.origin ? [] : OF_ORIGIN),
  ];
  for (const name of gone) {
    headers.delete(name);
  }
  const from = request.url.hostname;
  const next = { ...request, url, headers, from };
  return becomesGet ? { ...next, method: "GET", body: null } : next;
}

/** When a request ends though it has no answer: at a time, or when its signal is aborted. */
interface Limits {
  /** Nothing for a body that goes on for as long as the server wants. */
  end: Instant | undefined;
  signal: AbortSignal | undefined;
}

/** The last answer to a request, with what asked for it. */
interface Final {
  answer: Opened;
  method: string;
  url: string;
  /** Where the request began, when a redirect led it to another place. */
  first: string | undefined;
}

let made: (options: ClientOptions) => HttpClient;
let openedBy: (client: HttpClient, url: URL, init: ClientRequestInit) => Promise<Final>;

/** A client with its connections in each core. */
export class HttpClient {
  readonly #id: i64;
  readonly #options: ClientOptions;

  static {
    made = (options) => new HttpClient(options);
    openedBy = (client, url, init) =>
      client.#follow(client.#outgoing("GET", url, init), { end: undefined, signal: init.signal });
  }

  private constructor(options: ClientOptions) {
    this.#options = options;
    this.#id = newClient(options);
  }

  async request(method: string, url: string | URL, init: ClientRequestInit = {}): Promise<
    Response
  > {
    const time = init.timeout ?? this.#options.timeout ?? TIMEOUT;
    const { signal } = init;
    const limits = { end: Instant.now().add(time), signal };
    const final = await this.#follow(this.#outgoing(method, url, init), limits);
    const { status, reason, headers } = final.answer;
    const bytes = await bodyOf(final.answer.body, signal);
    const hasBody = final.method !== "HEAD" && status !== 204 && status !== 304;
    const given = new AnswerHeaders([...headers.entries()]);
    const parts = { status: Number(status), statusText: reason, headers: given };
    const from = final.first === undefined ? undefined : new Address(final.first);
    const answer = Answer.received$(
      parts,
      new Body(hasBody ? retyped<Readonly<Uint8Array>, Octets>(bytes.asUint8Array()) : null),
      new Address(final.url),
      from,
    );
    return retyped<Answer, Response>(answer);
  }

  /** Sends a request and follows its redirects. */
  async #follow(first: Outgoing, limits: Limits): Promise<Final> {
    const most = this.#options.followRedirects ?? REDIRECTS;
    let request = first;
    for (let count: i32 = 0;; count += 1) {
      const answer = await this.#attempts(request, limits);
      const next = most === 0
        ? null
        : redirected(request, answer.status, answer.headers.get("location"));
      if (next === null) {
        const { method, url } = request;
        return { answer, method, url: url.href, first: count > 0 ? first.url.href : undefined };
      }
      await bodyOf(answer.body, limits.signal);
      if (count === most) {
        throw wrong("ERR_HTTP_REDIRECT", `more than ${most} redirects`);
      }
      request = next;
    }
  }

  get(url: string | URL, init?: ClientRequestInit): Promise<Response> {
    return this.request("GET", url, init);
  }

  post(url: string | URL, init?: ClientRequestInit): Promise<Response> {
    return this.request("POST", url, init);
  }

  put(url: string | URL, init?: ClientRequestInit): Promise<Response> {
    return this.request("PUT", url, init);
  }

  patch(url: string | URL, init?: ClientRequestInit): Promise<Response> {
    return this.request("PATCH", url, init);
  }

  delete(url: string | URL, init?: ClientRequestInit): Promise<Response> {
    return this.request("DELETE", url, init);
  }

  head(url: string | URL, init?: ClientRequestInit): Promise<Response> {
    return this.request("HEAD", url, init);
  }

  stats(): ClientStats {
    const call = answeredNow(clientCall(COUNT).number(this.#id));
    const [open, idle] = [wrapped<i64, i32>(call.numberAt(0)), wrapped<i64, i32>(call.numberAt(1))];
    const stats = { open, idle, requests: call.numberAt(2), reused: call.numberAt(3) };
    call.end();
    return stats;
  }

  async close(): Promise<void> {
    doneNow(clientCall(CLOSE_IDLE).number(this.#id));
  }

  /** The first request to go, with what the client adds to it. */
  #outgoing(method: string, to: string | URL, init: ClientRequestInit): Outgoing {
    const url = new URL(to, this.#options.baseUrl);
    const { query } = init;
    if (query !== undefined) {
      for (const [name, value] of query.entries()) {
        url.searchParams.append(name, `${value}`);
      }
    }
    const headers = new Headers(this.#options.headers);
    if (init.headers !== undefined) {
      new Headers(init.headers).forEach((value, name) => headers.set(name, value));
    }
    const body = givenBody(init, headers);
    // `Request` checks the method and the URL, and gives the name of the method its usual form.
    const checked = new Request(url, { method });
    if (body !== null && (checked.method === "GET" || checked.method === "HEAD")) {
      throw new TypeError(`A request with the method ${checked.method} has no body`);
    }
    return { method: checked.method, url, headers, body, from: "", limit: 0 };
  }

  /** Sends a request until it goes well, it cannot go again or the time ends. */
  async #attempts(request: Outgoing, limits: Limits): Promise<Opened> {
    const { end, signal } = limits;
    const attempts = new Attempts(request.method, this.#options.retry ?? {});
    while (true) {
      let wait: number | null;
      try {
        const answer = await this.#once(request, limits);
        wait = attempts.afterStatus(answer.status, answer.headers.get("retry-after"));
        if (wait === null || !hasTime(end, wait)) {
          return answer;
        }
        await bodyOf(answer.body, signal);
      } catch (error) {
        wait = attempts.afterError(error);
        if (wait === null || !hasTime(end, wait)) {
          throw error;
        }
      }
      await waitUnless(wait, signal);
    }
  }

  async #once(request: Outgoing, { end, signal }: Limits): Promise<Opened> {
    const { jar } = this.#options;
    const { url } = request;
    const headers = new Headers(request.headers);
    const cookies = headers.has("cookie") ? [] : jar?.get(url) ?? [];
    if (cookies.length > 0) {
      headers.set("cookie", cookies.map(({ name, value }) => `${name}=${value}`).join("; "));
    }
    const limit = nanosOf(end?.since(Instant.now()));
    const send = () => open(this.#id, { ...request, headers, limit }, signal);
    const answer = await observed(request, headers, send);
    for (const cookie of answer.headers.getSetCookie()) {
      jar?.set(url, cookie);
    }
    return answer;
  }
}

function hasTime(end: Instant | undefined, millis: number): boolean {
  return end === undefined || end.since(Instant.now()).totalMillis() > millis;
}

export function httpClient(options: ClientOptions = {}): HttpClient {
  return made(options);
}

/** The answer to a GET whose body the caller reads, for as long as it comes. */
export async function openedFrom(client: HttpClient, url: URL, init: ClientRequestInit): Promise<
  Final
> {
  if (replacement() !== null) {
    throw new Error(`the test answers its requests, and none is a stream of events: ${url.href}`);
  }
  return openedBy(client, url, init);
}

/** An answer whose body is all in memory, or nothing when it is larger than who asked wants. */
interface Whole {
  status: i32;
  headers: Headers;
  body: Bytes | null;
}

/** The answer to a GET, with a body of up to `most` bytes. */
export async function wholeFrom(
  client: HttpClient,
  url: URL,
  most: i64,
  signal: AbortSignal,
): Promise<Whole> {
  const { answer } = await openedBy(client, url, { signal });
  const { status, headers } = answer;
  return { status, headers, body: await bodyWithin(answer.body, most, signal) };
}
