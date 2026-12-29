// A request to one server and its answer, with no redirect and no other attempt (034 FR-002, FR-003).
import { Bytes, bytesOver, partOfAny } from "../../bytes/bytes.ts";
import type { Call } from "../../lang/calls.ts";
import { answered } from "../../net/calls.ts";
import { wholeOf, wrapped } from "../../net/native.ts";
import { clientCall, READ, SEND } from "./calls.ts";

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

/** Reads the rest of a body, which leaves its connection for another request. */
export async function bodyOf(id: i64): Promise<string> {
  const parts: Bytes[] = [];
  while (true) {
    const call = await answered(clientCall(READ).number(id));
    const length = call.numberAt(0);
    if (length === 0) {
      call.end();
      return Bytes.concat(parts).toText();
    }
    parts.push(bytesOver({ bytes: call.bytesAt(0), start: 0, length }));
    call.end();
  }
}

/** Sends a request with the client `id` and waits for the start of its answer. */
export async function open(id: i64, request: Outgoing): Promise<Opened> {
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
    .number(wholeOf(headers.length));
  for (const [name, value] of headers) {
    call.text(name).text(value);
  }
  if (request.body !== null) {
    call.bytes(partOfAny(request.body));
  }
  await answered(call);
  const answer = {
    status: wrapped<i64, i32>(call.numberAt(1)),
    reason: call.textAt(0),
    headers: headersOf(call),
    body: call.numberAt(0),
  };
  call.end();
  return answer;
}
