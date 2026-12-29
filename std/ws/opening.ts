// How a WebSocket that this program starts opens (035 FR-002).
import { CONNECT_SOCKET, clientCall } from "../http/client/calls.ts";
import { portOf } from "../http/client/exchange.ts";
import { answered, NONE, nanosOf } from "../net/calls.ts";
import { wholeOf } from "../net/native.ts";
import { pemOf, type TlsClientOptions } from "../net/tls.ts";
import { Duration } from "../time/duration.ts";
import type { Fields } from "../web/native.ts";

const CONNECT_TIMEOUT: Duration = Duration.seconds(10);
/** The code of a connection that ended without a word (RFC 6455, section 7.4.1). */
export const LOST = 1006;

/** What `ws.connect` takes. */
export interface ConnectOptions {
  protocols?: string[];
  headers?: [string, string][] | Fields | Headers;
  /** The time for the connection and its handshake: 10 seconds by default. */
  timeout?: Duration;
  /** The most bytes of a message that comes: 16 MiB by default. */
  maxMessage?: i64;
  /** Whether to offer `permessage-deflate`, which is the default. */
  compress?: boolean;
  tls?: Pick<TlsClientOptions, "ca" | "cert" | "crl" | "key">;
  /** Ends the attempt with its reason. A WebSocket that has started goes on. */
  signal?: AbortSignal;
}

/** A token of HTTP (RFC 9110, section 5.6.2), as the name of a protocol has to be. */
const TOKEN = /^[!#$%&'*+\-.^_`|~0-9A-Za-z]+$/;

export function checkedProtocols(protocols: string[]): string[] {
  if (
    new Set(protocols).size !== protocols.length || !protocols.every((name) => TOKEN.test(name))
  ) {
    throw new SyntaxError("The protocols of a WebSocket are different tokens of HTTP");
  }
  return protocols;
}

/** What the two sides of a WebSocket agreed. */
export interface Opened {
  /** The number of the socket, for the calls. */
  id: i64;
  protocol: string;
  extensions: string;
}

/** Connects to `target`, whose scheme says whether the connection has TLS. */
export async function opened(target: URL, options: ConnectOptions): Promise<Opened> {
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
  await answered(call, options.signal);
  const extensions = call.numberAt(1) === 1 ? "permessage-deflate" : "";
  const made = { id: call.numberAt(0), protocol: call.textAt(0), extensions };
  call.end();
  return made;
}
