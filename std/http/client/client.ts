// `httpClient`.
import { i32 } from "rt:num";

import { Bytes } from "../../bytes/bytes.ts";
import type { HashMap } from "../../collections/structures/hashmap.ts";
import { json } from "../../json/mod.ts";
import { retyped } from "../../lang/native.ts";
import type { Uint8Array as Octets } from "../../lang/typed_arrays.ts";
import { waitUnless } from "../../net/aborts.ts";
import { answeredNow, doneNow, nanosOf } from "../../net/calls.ts";
import { NetError } from "../../net/errors.ts";
import { wrapped } from "../../net/native.ts";
import { Duration } from "../../time/duration.ts";
import { Instant } from "../../time/instant.ts";
import { Body, chunkOf } from "../../web/body.ts";
import { Headers as AnswerHeaders } from "../../web/headers.ts";
import type { Fields } from "../../web/native.ts";
import { Response as Answer } from "../../web/response.ts";
import { URL as Address } from "../../web/url.ts";
import { introduce } from "../../web/user_agent.ts";
import { replacement } from "../replaced.ts";
import { CLOSE_IDLE, COUNT, clientCall } from "./calls.ts";
import { HttpClientError } from "./errors.ts";
import {
  arriving,
  bodyOf,
  bodyWithin,
  leave,
  open,
  type Opened,
  type Outgoing,
  passOver,
} from "./exchange.ts";
import { observed } from "./observed.ts";
import { type ClientOptions, newClient } from "./options.ts";
import { Attempts } from "./retry.ts";

/** What a request of an `HttpClient` sends, and how long it may take. */
export interface ClientRequestInit {
  headers?: [string, string][] | Fields | Headers;
  /** A stream is read before the request goes, so that a retry and a redirect can send it again. */
  body?: BodyInit | Bytes | null;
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
/** The headers that go away with the body of a request. */
const OF_BODY = [
  "content-encoding",
  "content-language",
  "content-length",
  "content-location",
  CONTENT_TYPE,
];
/** The headers that are only for the origin that the program asked. */
const OF_ORIGIN = ["authorization", "cookie", "host", "proxy-authorization"];
const WITH_LOCATION = [301, 302, 303, 307, 308];
/** The statuses whose answers have no body. */
const WITHOUT_BODY = [204, 205, 304];

/** The error of a request whose time ends, as the one that the connection gives. */
function late(): NetError {
  return new NetError("request ETIMEDOUT", "ETIMEDOUT", "request");
}

function wrong(code: string, message: string): NetError {
  return new NetError(`request ${code}: ${message}`, code, "request");
}

async function givenBody(init: ClientRequestInit, headers: Headers, limits: Limits): Promise<
  Bytes | null
> {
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
  // An answer has every kind of body and says its type.
  const given = new Response(body);
  const type = given.headers.get(CONTENT_TYPE);
  if (type !== null && !headers.has(CONTENT_TYPE)) {
    headers.set(CONTENT_TYPE, type);
  }
  return body instanceof ReadableStream
    ? await readWithin(body, limits)
    : Bytes.from(await given.bytes());
}

/** Reads a stream of the program within the time of the request. */
async function readWithin(body: ReadableStream<unknown>, { end, signal }: Limits): Promise<Bytes> {
  const over = new AbortController();
  const time = end === undefined
    ? undefined
    : setTimeout(() => over.abort(late()), end.since(Instant.now()).totalMillis());
  const stops = signal === undefined ? over.signal : AbortSignal.any([over.signal, signal]);
  const parts: Bytes[] = [];
  const kept = new WritableStream<unknown>({
    write: (part) => void parts.push(Bytes.from(retyped<Octets, Uint8Array>(chunkOf(part)))),
  });
  try {
    await body.pipeTo(kept, { signal: stops });
  } finally {
    clearTimeout(time);
  }
  return Bytes.concat(parts);
}

function isHttp({ protocol }: URL): boolean {
  return protocol === "http:" || protocol === "https:";
}

/** The request after a redirect to `location` (Fetch, section 4.4), or `null` when the answer is no redirect. */
function redirected(request: Outgoing, status: i32, location: string | null): Outgoing | null {
  if (location === null || !WITH_LOCATION.includes(status)) {
    return null;
  }
  if (!URL.canParse(location, request.url)) {
    throw wrong("ERR_HTTP_REDIRECT", "the server redirects to a location that is no URL");
  }
  const url = new URL(location, request.url);
  if (!isHttp(url)) {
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

/** The request after `answer`, whose body goes away when there is no right one. */
function followed(request: Outgoing, answer: Opened): Outgoing | null {
  try {
    return redirected(request, answer.status, answer.headers.get("location"));
  } catch (error) {
    leave(answer.body);
    throw error;
  }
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

/** The value in the JSON of an answer. */
async function valueOf<T>(answer: Response): Promise<T> {
  const text = await answer.text();
  if (!answer.ok) {
    throw new HttpClientError(i32(answer.status), answer.url, text);
  }
  return json.parse<T>(text);
}

let made: (options: ClientOptions) => HttpClient;
let openedBy: (client: HttpClient, url: URL, init: ClientRequestInit) => Promise<Final>;

/**
 * A client with its connections in each core.
 * @example
 * ```ts
 * async function userName(client: HttpClient, id: i32): Promise<string> {
 *   const answer = await client.get(`/users/${id}`);
 *   return await answer.text();
 * }
 * ```
 */
export class HttpClient {
  readonly #id: i64;
  readonly #options: ClientOptions;

  static {
    made = (options) => new HttpClient(options);
    openedBy = (client, url, init) =>
      client.#sent("GET", url, init, { end: undefined, signal: init.signal });
  }

  private constructor(options: ClientOptions) {
    this.#options = options;
    this.#id = newClient(options);
  }

  /** The body of the answer comes as the program reads it. Its connection is free at the end, or when it is cancelled. */
  async request(method: string, url: string | URL, init: ClientRequestInit = {}): Promise<
    Response
  > {
    const time = init.timeout ?? this.#options.timeout ?? TIMEOUT;
    const { signal } = init;
    const limits = { end: Instant.now().add(time), signal };
    const final = await this.#sent(method, url, init, limits);
    const { status, reason, headers } = final.answer;
    const hasBody = final.method !== "HEAD" && !WITHOUT_BODY.includes(status);
    if (!hasBody) {
      // Its end leaves the connection for another request.
      await bodyOf(final.answer.body, signal);
    }
    const given = new AnswerHeaders([...headers.entries()]);
    const parts = { status: Number(status), statusText: reason, headers: given };
    const from = final.first === undefined ? undefined : new Address(final.first);
    const answer = Answer.received$(
      parts,
      hasBody ? arriving(final.answer.body, signal) : new Body(null),
      new Address(final.url),
      from,
    );
    return retyped<Answer, Response>(answer);
  }

  async #sent(method: string, to: string | URL, init: ClientRequestInit, limits: Limits): Promise<
    Final
  > {
    return await this.#follow(await this.#outgoing(method, to, init, limits), limits);
  }

  /** Sends a request and follows its redirects. */
  async #follow(first: Outgoing, limits: Limits): Promise<Final> {
    const most = this.#options.followRedirects ?? REDIRECTS;
    let request = first;
    for (let count: i32 = 0;; count += 1) {
      const answer = await this.#attempts(request, limits);
      const next = most === 0 ? null : followed(request, answer);
      if (next === null) {
        const { method, url } = request;
        return { answer, method, url: url.href, first: count > 0 ? first.url.href : undefined };
      }
      await passOver(answer.body, limits.signal);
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

  /** The value of the answer to a GET. A status that is not of success is an `HttpClientError`. */
  async getJson<T>(url: string | URL, init?: ClientRequestInit): Promise<T> {
    return await valueOf<T>(await this.request("GET", url, init));
  }

  /** Sends `body` as JSON in a POST and gives the value of the answer, as `getJson` does. */
  async postJson<B, T>(url: string | URL, body: B, init: ClientRequestInit = {}): Promise<T> {
    const headers = new Headers(init.headers ?? []);
    if (!headers.has(CONTENT_TYPE)) {
      headers.set(CONTENT_TYPE, JSON_TYPE);
    }
    const sent = { ...init, headers, body: json.stringify(body), json: undefined };
    return await valueOf<T>(await this.request("POST", url, sent));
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
  async #outgoing(
    method: string,
    to: string | URL,
    init: ClientRequestInit,
    limits: Limits,
  ): Promise<Outgoing> {
    const url = new URL(to, this.#options.baseUrl);
    if (!isHttp(url)) {
      throw new TypeError(`An HTTP client does not take the scheme ${url.protocol}`);
    }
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
    introduce(headers);
    // `Request` checks the method and the URL, and gives the name of the method its usual form.
    const checked = new Request(url, { method });
    const isWithout = checked.method === "GET" || checked.method === "HEAD";
    if (isWithout && (init.json !== undefined || (init.body ?? null) !== null)) {
      throw new TypeError(`A request with the method ${checked.method} has no body`);
    }
    const body = await givenBody(init, headers, limits);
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
        await passOver(answer.body, signal);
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

/**
 * A client for the requests to one service, with its address, headers, time limit and retries.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * const api = httpClient({ baseUrl: "https://api.example.com", timeout: Duration.seconds(5) });
 * async function status(): Promise<number> {
 *   return (await api.get("/status")).status;
 * }
 * ```
 */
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
