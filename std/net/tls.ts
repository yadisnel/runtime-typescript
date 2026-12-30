// `tls` of `rt:net` (032 FR-004, FR-013).

import { Bytes, partOfAny } from "../bytes/bytes.ts";
import type { Call } from "../lang/calls.ts";
import type { Duration } from "../time/duration.ts";
import {
  ACCEPT_TLS,
  answeredNow,
  CONNECT_TLS,
  doneNow,
  nanosOf,
  netCall,
  NEW_SERVER,
  NONE,
  RELOAD,
  UPGRADE,
  whole,
} from "./calls.ts";
import { checkedPort } from "./errors.ts";
import { wholeOf } from "./native.ts";
import { type TcpStream, takenFrom } from "./stream.ts";
import { secureFrom, type TlsStream } from "./tls-stream.ts";

type Pem = string | Bytes;

/** How a client checks the server of a TLS connection, and the certificate that it shows. */
export interface TlsClientOptions {
  ca?: Pem;
  cert?: Pem;
  key?: Pem;
  alpn?: string[];
  servername?: string;
  minVersion?: "1.2" | "1.3";
  insecureSkipVerify?: boolean;
  ocsp?: "stapled" | "required" | "off";
  crl?: Pem;
  timeout?: Duration;
}

interface AcceptOptions {
  timeout?: Duration;
}

interface ReloadOptions {
  cert: Pem;
  key: Pem;
  ocspResponse?: Bytes;
}

interface ServerOptions extends ReloadOptions {
  alpn?: string[];
  clientCa?: Pem;
  requireClientCert?: boolean;
  clientCrl?: Pem;
  minVersion?: "1.2" | "1.3";
}

/**
 * The text of a certificate or of a key, empty for none.
 * @internal
 */
export function pemOf(pem: Pem | undefined): string {
  if (pem === undefined) {
    return "";
  }
  return typeof pem === "string" ? pem : pem.toText();
}

/**
 * What to do with the OCSP response, as the crate numbers it.
 * @internal
 */
export function numberOfStaples(ocsp: "stapled" | "required" | "off"): i64 {
  switch (ocsp) {
    case "stapled":
      return 0;
    case "required":
      return 1;
    case "off":
      return 2;
  }
}

/** Adds the protocols after how many there are. */
function withProtocols(call: Call, alpn: string[]): Call {
  call.number(wholeOf(alpn.length));
  for (const protocol of alpn) {
    call.text(protocol);
  }
  return call;
}

/**
 * Adds the options of a client, as `client_options` of `crates/rt-std-net` reads them.
 * @internal
 */
export function withOptions(call: Call, options: TlsClientOptions): Call {
  call
    .text(pemOf(options.ca))
    .text(pemOf(options.cert))
    .text(pemOf(options.key))
    .text(pemOf(options.crl))
    .flag(options.minVersion === "1.3")
    .flag(options.insecureSkipVerify ?? false)
    .number(numberOfStaples(options.ocsp ?? "stapled"));
  return withProtocols(call, options.alpn ?? []);
}

/**
 * Opens a TLS connection and checks the certificate of the server.
 * @example
 * ```ts
 * async function expiry(host: string): Promise<string | undefined> {
 *   await using stream = await tls.connect(host, 443, { alpn: ["http/1.1"] });
 *   return stream.peerCertificate?.validTo.toString();
 * }
 * ```
 */
export async function connect(host: string, port: i32, options: TlsClientOptions = {}): Promise<
  TlsStream
> {
  const call = netCall(CONNECT_TLS)
    .text(host)
    .number(whole(checkedPort(port)))
    .number(nanosOf(options.timeout))
    .text("")
    .flag(true)
    .number(NONE)
    .text(options.servername ?? host);
  return await secureFrom(withOptions(call, options));
}

/**
 * Starts TLS on a connection that is already open.
 * @example
 * ```ts
 * async function secured(host: string): Promise<TlsStream> {
 *   const plain = await tcp.connect(host, 5432);
 *   return await tls.upgrade(plain, { servername: host });
 * }
 * ```
 */
export async function upgrade(stream: TcpStream, options: TlsClientOptions = {}): Promise<
  TlsStream
> {
  const call = netCall(UPGRADE)
    .number(takenFrom(stream))
    .number(nanosOf(options.timeout))
    .text(options.servername ?? stream.remoteAddr.address);
  return await secureFrom(withOptions(call, options));
}

let numberOfConfig: (config: TlsServerConfig) => i64;
let configured: (id: i64) => TlsServerConfig;

/**
 * Starts TLS as the server of a connection that was accepted.
 * @example
 * ```ts
 * async function greet(listener: TcpListener, config: TlsServerConfig): Promise<void> {
 *   await using stream = await tls.accept(await listener.accept(), config);
 *   await stream.write("hello");
 * }
 * ```
 */
export async function accept(
  stream: TcpStream,
  config: TlsServerConfig,
  options: AcceptOptions = {},
): Promise<TlsStream> {
  const call = netCall(ACCEPT_TLS)
    .number(takenFrom(stream))
    .number(numberOfConfig(config))
    .number(nanosOf(options.timeout));
  return await secureFrom(call);
}

/**
 * What a server says of itself to its clients.
 * @example
 * ```ts
 * async function renew(config: TlsServerConfig, cert: string, key: string): Promise<void> {
 *   config.reload({ cert, key });
 * }
 * ```
 */
export class TlsServerConfig {
  readonly #id: i64;

  static {
    numberOfConfig = (config) => config.#id;
    configured = (id) => new TlsServerConfig(id);
  }

  private constructor(id: i64) {
    this.#id = id;
  }

  reload(options: ReloadOptions): void {
    const call = netCall(RELOAD)
      .number(this.#id)
      .text(pemOf(options.cert))
      .text(pemOf(options.key))
      .bytes(partOfAny(options.ocspResponse ?? Bytes.empty()));
    doneNow(call);
  }
}

/**
 * The certificate and the options of a TLS server.
 * @example
 * ```ts
 * function configOf(cert: string, key: string): TlsServerConfig {
 *   return tls.serverConfig({ cert, key, alpn: ["h2", "http/1.1"] });
 * }
 * ```
 */
export function serverConfig(options: ServerOptions): TlsServerConfig {
  const call = netCall(NEW_SERVER)
    .text(pemOf(options.cert))
    .text(pemOf(options.key))
    .text(pemOf(options.clientCa))
    .text(pemOf(options.clientCrl))
    .flag(options.minVersion === "1.3")
    .flag(options.requireClientCert ?? false)
    .bytes(partOfAny(options.ocspResponse ?? Bytes.empty()));
  answeredNow(withProtocols(call, options.alpn ?? []));
  const config = configured(call.numberAt(0));
  call.end();
  return config;
}
