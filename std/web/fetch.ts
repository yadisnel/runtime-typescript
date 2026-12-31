// What `fetch` does with a request before and after the network: the Fetch standard for a client that is
// no browser. The client of `rt:http` is the transport.
import type { AbortSignal } from "./abort.ts";
import { Body, bodyOf, type BodySource } from "./body.ts";
import { dataContent } from "./data_url.ts";
import { Headers } from "./headers.ts";
import { ReadableStream } from "./readable.ts";
import { Request, type RequestJar, type RequestParts } from "./request.ts";
import { Response } from "./response.ts";
import { URL } from "./url.ts";
import { introduce } from "./user_agent.ts";

const MOST_REDIRECTS = 20;
const REDIRECTS = [301, 302, 303, 307, 308];
const SEE_OTHER = 303;
/** The headers of a request that say something of its body. */
const OF_BODY = [
  "content-encoding",
  "content-language",
  "content-length",
  "content-location",
  "content-type",
];
/** The headers that only the server they were written for gets. */
const OF_ORIGIN = ["authorization", "cookie", "host", "proxy-authorization"];

/** One request to one server. */
export interface Outgoing {
  readonly method: string;
  /** Without a fragment, with the scheme `http:` or `https:`. */
  readonly url: URL;
  readonly headers: Headers;
  readonly body: Body;
  /** Ends the request, also while its answer is being read. */
  readonly signal: AbortSignal;
}

/** The answer of a server, whose body may still be on its way. */
export interface Incoming {
  readonly status: number;
  readonly statusText: string;
  readonly headers: Headers;
  readonly body: BodySource | null;
}

/** What takes a request to its server. It rejects with a `TypeError` when the network fails. */
export interface Transport {
  send(request: Outgoing): Promise<Incoming>;
}

export function failure(message: string, cause?: Error): TypeError {
  const error = new TypeError(message, cause === undefined ? {} : { cause });
  error.code = "ERR_FETCH_FAILED";
  return error;
}

function isRedirect({ status, headers }: Incoming): boolean {
  return REDIRECTS.includes(status) && headers.has("location");
}

/** The URL where `answer`, a redirect, sends the request that went to `from`. */
function locationOf(answer: Incoming, from: URL): URL {
  const url = URL.parse(answer.headers.get("location") ?? "", from.href);
  if (url === null) {
    throw failure("The server redirects to a location that is no URL");
  }
  if (url.protocol !== "http:" && url.protocol !== "https:") {
    throw failure(`The server redirects to the scheme ${url.protocol}`);
  }
  if (url.hash === "") {
    url.hash = from.hash;
  }
  return url;
}

/** Whether the request after a redirect is a GET without a body. */
function becomesGet(method: string, status: number): boolean {
  return status === SEE_OTHER
    ? method !== "GET" && method !== "HEAD"
    : status < SEE_OTHER && method === "POST";
}

/** The request after the answer `answer` to `last`, whose body was `body`, sends it to `url`. */
function redirected(last: Outgoing, answer: Incoming, url: URL, body: Body): Outgoing {
  const headers = new Headers(last.headers);
  const isGet = becomesGet(last.method, answer.status);
  if (isGet) {
    OF_BODY.forEach((name) => headers.delete(name));
  } else if (body.isStream) {
    throw failure(
      "The server redirects a request whose body is a stream, which nobody can send again",
    );
  }
  if (url.origin !== last.url.origin) {
    OF_ORIGIN.forEach((name) => headers.delete(name));
  }
  return {
    method: isGet ? "GET" : last.method,
    url,
    headers,
    body: isGet ? new Body(null) : body.again(),
    signal: last.signal,
  };
}

/** What `work` gives, unless `signal` is aborted first. */
async function unlessAborted<T>(signal: AbortSignal, work: Promise<T>): Promise<T> {
  const aborted = Promise.withResolvers<never>();
  const leave = signal.onAbort$(() => {
    try {
      signal.throwIfAborted();
    } catch (reason) {
      aborted.reject(reason);
    }
  });
  try {
    return await Promise.race([work, aborted.promise]);
  } finally {
    leave();
  }
}

/** Lets the body of `answer` go, which nobody will read. */
async function discard(answer: Incoming): Promise<void> {
  if (answer.body instanceof ReadableStream) {
    await answer.body.cancel();
  }
}

/** Sends `request` with the cookies that `jar` has for its URL, and leaves there those of the answer. */
async function withCookies(
  transport: Transport,
  request: Outgoing,
  jar: RequestJar | undefined,
): Promise<Incoming> {
  if (jar === undefined) {
    return transport.send(request);
  }
  const { href } = request.url;
  const headers = new Headers(request.headers);
  const cookies = headers.has("cookie") ? [] : jar.get(href);
  if (cookies.length > 0) {
    headers.set("cookie", cookies.map(({ name, value }) => `${name}=${value}`).join("; "));
  }
  const answer = await transport.send({ ...request, headers });
  for (const cookie of answer.headers.getSetCookie()) {
    jar.set(href, cookie);
  }
  return answer;
}

async function overNetwork(
  transport: Transport,
  request: Request,
  first: URL,
  jar: RequestJar | undefined,
): Promise<Response> {
  const headers = new Headers(request.headers);
  if (!headers.has("accept")) {
    headers.set("accept", "*/*");
  }
  introduce(headers);
  const { method, signal } = request;
  let outgoing: Outgoing = { method, url: first, headers, body: request.body$.move(), signal };
  let count = 0;
  for (;;) {
    const answer = await unlessAborted(signal, withCookies(transport, outgoing, jar));
    if (request.redirect === "manual" || !isRedirect(answer)) {
      const body = bodyOf(answer.body, new Headers());
      return Response.received$(answer, body, outgoing.url, count > 0 ? first : undefined);
    }
    await discard(answer);
    const next = locationOf(answer, outgoing.url);
    if (request.redirect === "error") {
      throw failure("The server redirects a request whose redirect mode is 'error'");
    }
    if (count === MOST_REDIRECTS) {
      throw failure(`The server redirects more than ${MOST_REDIRECTS} times`);
    }
    count += 1;
    outgoing = redirected(outgoing, answer, next, outgoing.body);
  }
}

/** `fetch` over `transport`. */
export async function fetchOver(
  transport: Transport,
  input: string | URL | Request,
  init?: RequestParts,
): Promise<Response> {
  const request = new Request(input, init);
  request.signal.throwIfAborted();
  const url = new URL(request.url);
  if (url.protocol === "http:" || url.protocol === "https:") {
    return overNetwork(transport, request, url, init?.jar);
  }
  if (url.protocol !== "data:") {
    throw failure(`fetch does not take the scheme ${url.protocol}`);
  }
  url.hash = "";
  const { type, bytes } = dataContent(url.href);
  const answer = { status: 200, statusText: "OK", headers: new Headers([["content-type", type]]) };
  return Response.received$(answer, new Body(bytes), url);
}
