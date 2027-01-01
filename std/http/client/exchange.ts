// A request to one server and its answer, with no redirect and no other attempt.
import { Bytes, bytesOver, MAX_BYTES, partOfAny } from "../../bytes/bytes.ts";
import type { Call } from "../../lang/calls.ts";
import { retyped } from "../../lang/native.ts";
import type { Uint8Array as Octets } from "../../lang/typed_arrays.ts";
import { answered } from "../../net/calls.ts";
import { wholeOf, wrapped } from "../../net/native.ts";
import type { AbortSignal as Watched } from "../../web/abort.ts";
import { type Arrival, streamOf } from "../../web/arriving.ts";
import { Body } from "../../web/body.ts";
import { bytesFrom } from "../../web/call_bytes.ts";
import { openReplaced, replacement, takeReplaced } from "../replaced.ts";
import { clientCall, LEAVE, READ, SEND } from "./calls.ts";

/** What goes to a server. */
export interface Outgoing {
  method: string;
  url: URL;
  headers: Headers;
  body: Bytes | null;
  /** The host that sent the request here, when it is another one. */
  from: string;
  /** The nanoseconds that it may take with its body, or `NONE`. */
  limit: i64;
}

/** An answer whose body has not been read. */
export interface Opened {
  status: i32;
  reason: string;
  headers: Headers;
  /** The number of the body, for `bodyOf`. */
  body: i64;
}

const HTTPS = "https:";
const HTTPS_PORT: i64 = 443;
const HTTP_PORT: i64 = 80;

/** The number of a body that goes in parts, for one that goes whole. */
const WHOLE: i64 = -1;
/** The most bytes that are read of a body that nobody wants: a new connection costs less than more of them. */
const MOST_UNWANTED: i64 = 65_536;
/** The place of the first header after the reason. */
const HEADERS = 1;

/** The port of a URL of HTTP or of WebSocket. */
export function portOf(url: URL): i64 {
  if (url.port !== "") {
    return wholeOf(Number(url.port));
  }
  return url.protocol === HTTPS || url.protocol === "wss:" ? HTTPS_PORT : HTTP_PORT;
}

function headersOf(call: Call): Headers {
  const texts = call.texts();
  const headers = new Headers();
  for (let place = HEADERS; place + 1 < texts.length; place += 2) {
    headers.append(texts[place] ?? "", texts[place + 1] ?? "");
  }
  return headers;
}

/** The next bytes of a body, none at its end. */
async function partOf(id: i64, signal: AbortSignal | undefined): Promise<Bytes> {
  const call = await answered(clientCall(READ).number(id), signal);
  const length = call.numberAt(0);
  const part = length === 0
    ? Bytes.empty()
    : bytesOver({ bytes: call.bytesAt(0), start: 0, length });
  call.end();
  return part;
}

/** Lets a body go, which nobody will read. */
export function leave(id: i64): void {
  if (id < 0) {
    takeReplaced(id);
    return;
  }
  const call = clientCall(LEAVE).number(id);
  call.now();
  call.end();
}

/** The body `id` for the program, which reads it as it comes. */
export function arriving(id: i64, signal: AbortSignal | undefined): Body {
  if (id < 0) {
    return new Body(retyped<Readonly<Uint8Array>, Octets>(takeReplaced(id).asUint8Array()));
  }
  const arrival: Arrival = {
    part: async () => {
      const call = await answered(clientCall(READ).number(id), signal);
      const part = bytesFrom(call, call.numberAt(0));
      call.end();
      return part;
    },
    leave: () => leave(id),
  };
  const watched = signal === undefined ? undefined : retyped<AbortSignal, Watched>(signal);
  return new Body(null, streamOf(arrival, watched));
}

/** Reads the rest of a body, which leaves its connection for another request. */
export async function bodyOf(id: i64, signal: AbortSignal | undefined): Promise<Bytes> {
  return await bodyWithin(id, MAX_BYTES, signal) ?? Bytes.empty();
}

/** Ends a body that nobody wants. A short one leaves its connection for another request. */
export async function passOver(id: i64, signal: AbortSignal | undefined): Promise<void> {
  await bodyWithin(id, MOST_UNWANTED, signal);
}

/** Reads the rest of a body, or nothing when it has more than `most` bytes. */
export async function bodyWithin(id: i64, most: i64, signal: AbortSignal | undefined): Promise<
  Bytes | null
> {
  if (id < 0) {
    const body = takeReplaced(id);
    return body.length > most ? null : body;
  }
  const parts: Bytes[] = [];
  let length: i64 = 0;
  try {
    while (true) {
      const part = await partOf(id, signal);
      if (part.length === 0) {
        return Bytes.concat(parts);
      }
      length += part.length;
      if (length > most) {
        leave(id);
        return null;
      }
      parts.push(part);
    }
  } catch (error) {
    // A read that never started has the body still.
    leave(id);
    throw error;
  }
}

/** Sends a request with the client `id` and waits for the start of its answer. */
export async function open(id: i64, request: Outgoing, signal: AbortSignal | undefined): Promise<
  Opened
> {
  const instead = replacement();
  if (instead !== null) {
    return openReplaced(instead, request, signal);
  }
  const { url } = request;
  const headers = [...request.headers.entries()];
  const call = clientCall(SEND)
    .number(id)
    .text(request.method)
    .text(url.hostname)
    .text(`${url.pathname}${url.search}`)
    .text(request.from)
    .flag(url.protocol === HTTPS)
    .number(portOf(url))
    .number(request.limit)
    .number(wholeOf(headers.length))
    .number(WHOLE);
  for (const [name, value] of headers) {
    call.text(name).text(value);
  }
  if (request.body !== null) {
    call.bytes(partOfAny(request.body));
  }
  await answered(call, signal);
  const answer = {
    status: wrapped<i64, i32>(call.numberAt(1)),
    reason: call.textAt(0),
    headers: headersOf(call),
    body: call.numberAt(0),
  };
  call.end();
  return answer;
}
