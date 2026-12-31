// The network of `fetch`: a client with its default options.
import type { Call } from "../lang/calls.ts";
import type { Uint8Array } from "../lang/typed_arrays.ts";
import type { AbortSignal } from "./abort.ts";
import { streamOf } from "./arriving.ts";
import { bytesFrom, done, withBytes } from "./call_bytes.ts";
import type { Incoming, Outgoing, Transport } from "./fetch.ts";
import { Headers } from "./headers.ts";
import { numberOf, wholeOf } from "./native.ts";
import { answered, clientCall, LEAVE, NEW, NONE, READ, SEND } from "./network_call.ts";
import { allowedBlocks, deniedBlocks } from "./outbound.ts";
import { Upload } from "./upload.ts";
import type { URL } from "./url.ts";

const CONNECT_NANOS: i64 = 10_000_000_000;
const HTTPS = "https:";
const HTTPS_PORT: i64 = 443;
const HTTP_PORT: i64 = 80;
/** The place of the first header of an answer, after its reason. */
const HEADERS = 1;
/** The statuses whose answers have no body. */
const WITHOUT_BODY = [204, 205, 304];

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
function sending(client: i64, request: Outgoing, body: Uint8Array | null, upload: i64): Call {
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
    .number(wholeOf(headers.length))
    .number(upload);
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

export class Network implements Transport {
  /** Whether it connects to private addresses and to those of this machine. */
  readonly #allowsPrivate: boolean;
  /** The client of this core, once there is a request. */
  #client: i64 = NONE;

  constructor(allowsPrivate: boolean) {
    this.#allowsPrivate = allowsPrivate;
  }

  async send(request: Outgoing): Promise<Incoming> {
    if (this.#client === NONE) {
      this.#client = newClient(this.#allowsPrivate);
    }
    const { body, signal } = request;
    if (!body.isStream) {
      const bytes = body.isPresent ? await body.bytes() : null;
      return received(request, sending(this.#client, request, bytes, NONE), signal, () => {});
    }
    const upload = new Upload(body, signal);
    try {
      const call = sending(this.#client, request, null, upload.id);
      return await received(request, call, upload.signal, () => upload.stop());
    } catch (error) {
      upload.stop();
      throw error;
    }
  }
}

/** The answer to `call`, which sends `request`. `finish` runs when nobody reads more of it. */
async function received(
  { method }: Outgoing,
  sent: Call,
  signal: AbortSignal,
  finish: () => void,
): Promise<Incoming> {
  const call = await answered(sent, signal);
  const id = call.numberAt(0);
  const status = numberOf(call.numberAt(1));
  const statusText = call.textAt(0);
  const headers = headersOf(call);
  call.end();
  if (method === "HEAD" || WITHOUT_BODY.includes(status)) {
    // Its end leaves the connection for another request.
    await partOf(id, signal);
    finish();
    return { status, statusText, headers, body: null };
  }
  const arrival = {
    part: async () => {
      const part = await partOf(id, signal);
      if (part.length === 0) {
        finish();
      }
      return part;
    },
    leave: () => {
      done(clientCall(LEAVE).number(id));
      finish();
    },
  };
  return { status, statusText, headers, body: streamOf(arrival, signal) };
}

export const network: Transport = new Network(false);
