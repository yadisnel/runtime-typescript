// What `fetch` does with a request before and after the network (021 FR-002): the Fetch standard for a client that is
// no browser. The client of `rt:http` (034) is the transport.
import type { AbortSignal } from "./abort.ts";
import { Body, bodyOf, type BodySource } from "./body.ts";
import { dataContent } from "./data_url.ts";
import { Headers } from "./headers.ts";
import { Request, type RequestParts } from "./request.ts";
import { Response } from "./response.ts";
import { URL } from "./url.ts";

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

function failure(message: string): TypeError {
  const error = new TypeError(message);
  error.code = "ERR_FETCH_FAILED";
  return error;
}

/** The URL where `answer` sends the request, or nothing when it is no redirect. */
function locationOf(answer: Incoming, from: URL): URL | undefined {
  const location = REDIRECTS.includes(answer.status) ? answer.headers.get("location") : null;
  if (location === null) {
    return undefined;
  }
  const url = URL.parse(location, from.href);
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

async function overNetwork(transport: Transport, request: Request, first: URL): Promise<Response> {
  const headers = new Headers(request.headers);
  if (!headers.has("accept")) {
    headers.set("accept", "*/*");
  }
  const { method, signal } = request;
  let outgoing: Outgoing = { method, url: first, headers, body: request.body$.move(), signal };
  let count = 0;
  for (;;) {
    const answer = await unlessAborted(signal, transport.send(outgoing));
    const next = request.redirect === "manual" ? undefined : locationOf(answer, outgoing.url);
    if (next === undefined) {
      const body = bodyOf(answer.body, new Headers());
      return Response.received$(answer, body, outgoing.url, count > 0 ? first : undefined);
    }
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
    return overNetwork(transport, request, url);
  }
  if (url.protocol !== "data:") {
    throw failure(`fetch does not take the scheme ${url.protocol}`);
  }
  url.hash = "";
  const { type, bytes } = dataContent(url.href);
  const answer = { status: 200, statusText: "OK", headers: new Headers([["content-type", type]]) };
  return Response.received$(answer, new Body(bytes), url);
}
