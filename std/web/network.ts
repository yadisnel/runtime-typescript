// The network of `fetch` (021 FR-002): a client of 034 with its default options. The operations are those of
// `crates/rt-std-http`, whose `client/calls.rs` has the same numbers and says what each one takes.
import { Call } from "../lang/calls.ts";
import { retyped } from "../lang/native.ts";
import type { Uint8Array } from "../lang/typed_arrays.ts";
import type { AbortSignal } from "./abort.ts";
import { bytesFrom, done, withBytes } from "./call_bytes.ts";
import { failure, type Incoming, type Outgoing, type Transport } from "./fetch.ts";
import { Headers } from "./headers.ts";
import { httpClientModule, numberOf, wholeOf } from "./native.ts";
import { allowedBlocks, deniedBlocks } from "./outbound.ts";
import { ReadableStream } from "./readable.ts";
import { type ReadableByteStreamController } from "./readable_bytes.ts";
import type { URL } from "./url.ts";

const SEND: i64 = 0;
const READ: i64 = 1;
const NEW: i64 = 2;
const LEAVE: i64 = 3;
/** What the operations take for a number that was not given. */
const NONE: i64 = -1;
const CONNECT_NANOS: i64 = 10_000_000_000;
const HTTPS = "https:";
const HTTPS_PORT: i64 = 443;
const HTTP_PORT: i64 = 80;
/** The places of the texts of a failed answer. */
const MESSAGE: i64 = 0;
const CODE: i64 = 1;
/** The place of the first header of an answer, after its reason. */
const HEADERS = 1;
/** The statuses whose answers have no body. */
const WITHOUT_BODY = [204, 205, 304];

function clientCall(operation: i64): Call {
  return new Call(httpClientModule(), operation);
}

/** The error of a call that failed, which ends it. */
function errorOf(call: Call): TypeError {
  const cause = new Error(call.textAt(MESSAGE));
  cause.code = call.textAt(CODE);
  call.end();
  return failure(cause.message, cause);
}

/** Runs a call that `signal` stops. Whoever asks for it ends the call. */
async function answered(call: Call, signal: AbortSignal): Promise<Call> {
  if (signal.aborted) {
    call.end();
    signal.throwIfAborted();
  }
  const forget = signal.onAbort$(() => call.cancel());
  await call.start();
  forget();
  if (!call.hasFailed) {
    return call;
  }
  const error = errorOf(call);
  signal.throwIfAborted();
  throw error;
}

/** Makes a client, as `newClient` of `rt:http` does without other options. */
function newClient(allowsPrivate: boolean): i64 {
  const [allowed, denied] = [allowedBlocks(), deniedBlocks()];
  const call = clientCall(NEW)
    .flag(true)
    .number(NONE)
    .number(NONE)
    .number(CONNECT_NANOS)
    .flag(true)
    .flag(allowsPrivate)
    .flag(false)
    .flag(false)
    .flag(false)
    .number(0)
    .number(wholeOf(allowed.length))
    .number(wholeOf(denied.length))
    .text("")
    .text("")
    .text("")
    .text("")
    .text("");
  for (const block of [...allowed, ...denied]) {
    call.text(block);
  }
  return done(call);
}

function portOf(url: URL): i64 {
  if (url.port !== "") {
    return wholeOf(Number(url.port));
  }
  return url.protocol === HTTPS ? HTTPS_PORT : HTTP_PORT;
}

/** The request as `SEND` takes it, with its `body` when it has one. */
function sending(client: i64, request: Outgoing, body: Uint8Array | null): Call {
  const { url } = request;
  const headers = [...request.headers];
  const call = clientCall(SEND)
    .number(client)
    .text(request.method)
    .text(url.hostname)
    .text(`${url.pathname}${url.search}`)
    .text("")
    .flag(url.protocol === HTTPS)
    .number(portOf(url))
    .number(NONE)
    .number(wholeOf(headers.length));
  for (const [name, value] of headers) {
    call.text(name).text(value);
  }
  return body === null ? call : withBytes(call, body);
}

function headersOf(call: Call): Headers {
  const texts = call.texts();
  const headers = new Headers();
  for (let place = HEADERS; place + 1 < texts.length; place += 2) {
    headers.append(texts[place] ?? "", texts[place + 1] ?? "");
  }
  return headers;
}

/** The next bytes of the body `id`, none at its end. */
async function partOf(id: i64, signal: AbortSignal): Promise<Uint8Array> {
  const call = await answered(clientCall(READ).number(id), signal);
  const part = bytesFrom(call, call.numberAt(0));
  call.end();
  return part;
}

/** The body `id` as it comes. A program that does not want the rest cancels it, which closes its connection. */
function streamOf(id: i64, signal: AbortSignal): ReadableStream<Uint8Array> {
  let isOver = false;
  let forget: (() => void) | undefined;
  const end = (): void => {
    isOver = true;
    forget?.();
  };
  const leave = (): void => {
    if (!isOver) {
      end();
      done(clientCall(LEAVE).number(id));
    }
  };
  return new ReadableStream<Uint8Array>({
    type: "bytes",
    start: (given) => {
      // The program may be reading no part when its signal is aborted.
      forget = signal.onAbort$(() => {
        leave();
        given.error(signal.reason);
      });
    },
    pull: async (given) => {
      const controller: ReadableByteStreamController = retyped(given);
      let part: Uint8Array;
      try {
        part = await partOf(id, signal);
      } catch (error) {
        leave();
        throw error;
      }
      if (part.length === 0) {
        end();
        controller.close();
        controller.byobRequest?.respond(0);
      } else {
        controller.enqueue(part);
      }
    },
    cancel: leave,
  });
}

export class Network implements Transport {
  /** Whether it connects to private addresses and to those of this machine. */
  readonly #allowsPrivate: boolean;
  /** The client of this core, once there is a request. */
  #client: i64 = NONE;

  constructor(allowsPrivate: boolean) {
    this.#allowsPrivate = allowsPrivate;
  }

  async send(request: Outgoing): Promise<Incoming> {
    const { body, signal, method } = request;
    const bytes = body.isPresent ? await body.bytes() : null;
    if (this.#client === NONE) {
      this.#client = newClient(this.#allowsPrivate);
    }
    const call = await answered(sending(this.#client, request, bytes), signal);
    const id = call.numberAt(0);
    const status = numberOf(call.numberAt(1));
    const statusText = call.textAt(0);
    const headers = headersOf(call);
    call.end();
    if (method === "HEAD" || WITHOUT_BODY.includes(status)) {
      // Its end leaves the connection for another request.
      await partOf(id, signal);
      return { status, statusText, headers, body: null };
    }
    return { status, statusText, headers, body: streamOf(id, signal) };
  }
}

export const network: Transport = new Network(false);
