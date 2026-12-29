// `ws.connect` (035 FR-001, FR-002, FR-006).
import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import {
  CLOSE_SOCKET,
  CONNECT_SOCKET,
  clientCall,
  LEAVE_SOCKET,
  NEXT_MESSAGE,
  SEND_MESSAGE,
} from "../http/client/calls.ts";
import { portOf } from "../http/client/exchange.ts";
import { answered, doneNow, NONE, nanosOf, whole } from "../net/calls.ts";
import { NetError } from "../net/errors.ts";
import { wholeOf } from "../net/native.ts";
import { pemOf, type TlsClientOptions } from "../net/tls.ts";
import { Duration } from "../time/duration.ts";
import type { Fields } from "../web/native.ts";

const CONNECT_TIMEOUT: Duration = Duration.seconds(10);
/** What a message is, in the answer of a call. */
const TEXT = 0;
const BYTES = 1;
/** The code of a connection that ended without a word (RFC 6455, section 7.4.1). */
const LOST = 1006;

/** What `ws.connect` takes. */
interface ConnectOptions {
  protocols?: string[];
  headers?: [string, string][] | Fields | Headers;
  /** The time for the connection and its handshake: 10 seconds by default. */
  timeout?: Duration;
  /** The most bytes of a message that comes: 16 MiB by default. */
  maxMessage?: i64;
  /** Whether to offer `permessage-deflate`, which is the default. */
  compress?: boolean;
  tls?: Pick<TlsClientOptions, "ca" | "cert" | "crl" | "key">;
}

let made: (id: i64, protocol: string) => ClientSocket;

/** A WebSocket that this program started. */
export class ClientSocket {
  /** The protocol that the server chose, empty for none. */
  readonly protocol: string;
  readonly #id: i64;
  #isOver = false;

  static {
    made = (id, protocol) => new ClientSocket(id, protocol);
  }

  private constructor(id: i64, protocol: string) {
    this.#id = id;
    this.protocol = protocol;
  }

  /** Sends a message, and waits until the system takes it. */
  async send(data: string | Bytes | Uint8Array): Promise<void> {
    const call = clientCall(SEND_MESSAGE).number(this.#id);
    if (typeof data === "string") {
      call.flag(true).text(data);
    } else {
      call.flag(false).bytes(partOfAny(data));
    }
    (await answered(call)).end();
  }

  /** Ends the WebSocket and waits for the other side, for 5 seconds at most. Ending it twice does nothing. */
  async close(code?: i32, reason: string = ""): Promise<void> {
    if (this.#isOver) {
      return;
    }
    const given = code === undefined ? NONE : whole(code);
    (await answered(clientCall(CLOSE_SOCKET).number(this.#id).number(given).text(reason))).end();
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.close();
  }

  /** The messages until the end. A connection that ends without a word throws a `NetError`. */
  async *[Symbol.asyncIterator](): AsyncGenerator<string | Bytes, void, unknown> {
    while (!this.#isOver) {
      const call = await answered(clientCall(NEXT_MESSAGE).number(this.#id));
      const kind = call.numberAt(0);
      if (kind === TEXT) {
        const text = call.textAt(0);
        call.end();
        yield text;
      } else if (kind === BYTES) {
        const length = call.numberAt(1);
        const data = length === 0
          ? Bytes.empty()
          : bytesOver({ bytes: call.bytesAt(0), start: 0, length });
        call.end();
        yield data;
      } else {
        const code = call.numberAt(1);
        call.end();
        this.#leave();
        if (code === LOST) {
          throw new NetError(
            "read ECONNRESET: the WebSocket ended without a word",
            "ECONNRESET",
            "read",
          );
        }
      }
    }
  }

  #leave(): void {
    if (!this.#isOver) {
      this.#isOver = true;
      doneNow(clientCall(LEAVE_SOCKET).number(this.#id));
    }
  }
}

function targetOf(url: string | URL): URL {
  const target = new URL(url);
  const isSocket = ["ws:", "wss:", "http:", "https:"].includes(target.protocol);
  if (!isSocket || target.hash !== "" || target.username !== "" || target.password !== "") {
    throw new SyntaxError(`${target.origin} is not the URL of a WebSocket`);
  }
  return target;
}

/** A token of HTTP (RFC 9110, section 5.6.2), as the name of a protocol has to be. */
const TOKEN = /^[!#$%&'*+\-.^_`|~0-9A-Za-z]+$/;

function checkedProtocols(protocols: string[]): string[] {
  if (
    new Set(protocols).size !== protocols.length || !protocols.every((name) => TOKEN.test(name))
  ) {
    throw new SyntaxError("The protocols of a WebSocket are different tokens of HTTP");
  }
  return protocols;
}

/** Starts a WebSocket with a server. */
export async function connect(url: string | URL, options: ConnectOptions = {}): Promise<
  ClientSocket,
> {
  const target = targetOf(url);
  const protocols = checkedProtocols(options.protocols ?? []);
  const headers = [...new Headers(options.headers).entries()];
  const { tls = {} } = options;
  const call = clientCall(CONNECT_SOCKET)
    .text(target.hostname)
    .text(`${target.pathname}${target.search}`)
    .text(pemOf(tls.ca))
    .text(pemOf(tls.cert))
    .text(pemOf(tls.key))
    .text(pemOf(tls.crl))
    .flag(target.protocol === "wss:" || target.protocol === "https:")
    .number(portOf(target))
    .number(nanosOf(options.timeout ?? CONNECT_TIMEOUT))
    .number(options.maxMessage ?? NONE)
    .flag(options.compress !== false)
    .number(wholeOf(headers.length))
    .number(wholeOf(protocols.length));
  for (const [name, value] of headers) {
    call.text(name).text(value);
  }
  for (const protocol of protocols) {
    call.text(protocol);
  }
  await answered(call);
  const socket = made(call.numberAt(0), call.textAt(0));
  call.end();
  return socket;
}
