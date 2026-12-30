// Connections with TLS (032 FR-004).

import { type Bytes, bytesOver } from "../bytes/bytes.ts";
import type { Call } from "../lang/calls.ts";
import type { Duration } from "../time/duration.ts";
import { Timestamp } from "../time/timestamp.ts";
import { addressAt, answered, type SocketAddr } from "./calls.ts";
import { type Side, Wire } from "./wire.ts";

/** The certificate of the other end of a TLS connection. */
export interface Certificate {
  readonly subject: string;
  readonly issuer: string;
  readonly validFrom: Timestamp;
  readonly validTo: Timestamp;
  readonly subjectAltNames: string[];
  readonly raw: Bytes;
}

/** The places of the numbers and the texts of an answer, after the number of the connection and its two addresses. */
const IS_13: i64 = 5;
const HAS_PROTOCOL: i64 = 6;
const HAS_CERTIFICATE: i64 = 7;
const VALID_FROM: i64 = 8;
const VALID_TO: i64 = 9;
const LENGTH: i64 = 10;
const PROTOCOL: i64 = 2;
const SUBJECT: i64 = 3;
const ISSUER: i64 = 4;
const FIRST_NAME: i32 = 5;

function certificateOf(call: Call): Certificate {
  return {
    subject: call.textAt(SUBJECT),
    issuer: call.textAt(ISSUER),
    validFrom: Timestamp.fromEpochSeconds(call.numberAt(VALID_FROM)),
    validTo: Timestamp.fromEpochSeconds(call.numberAt(VALID_TO)),
    subjectAltNames: call.texts().slice(FIRST_NAME),
    raw: bytesOver({ bytes: call.bytesAt(0), start: 0, length: call.numberAt(LENGTH) }),
  };
}

/**
 * A connection with TLS.
 * @example
 * ```ts
 * async function version(host: string): Promise<string> {
 *   await using stream = await tls.connect(host, 443);
 *   return stream.protocolVersion;
 * }
 * ```
 */
export class TlsStream {
  readonly localAddr: SocketAddr;
  readonly remoteAddr: SocketAddr;
  readonly alpnProtocol: string | null;
  readonly peerCertificate: Certificate | null;
  readonly protocolVersion: "TLSv1.2" | "TLSv1.3";
  readonly #wire: Wire;

  /** Reads the answer of a call that ended well. */
  constructor(call: Call) {
    this.#wire = new Wire(call.numberAt(0));
    this.localAddr = addressAt(call, 1, 0);
    this.remoteAddr = addressAt(call, 3, 1);
    this.protocolVersion = call.numberAt(IS_13) === 1 ? "TLSv1.3" : "TLSv1.2";
    this.alpnProtocol = call.numberAt(HAS_PROTOCOL) === 1 ? call.textAt(PROTOCOL) : null;
    this.peerCertificate = call.numberAt(HAS_CERTIFICATE) === 1 ? certificateOf(call) : null;
  }

  async read(buf?: Uint8Array): Promise<Bytes | null> {
    return await this.#wire.read(buf);
  }

  async write(data: Bytes | Uint8Array | string): Promise<void> {
    await this.#wire.write(data);
  }

  setNoDelay(on: boolean): void {
    this.#wire.setNoDelay(on);
  }

  setKeepAlive(idle: Duration | null): void {
    this.#wire.setKeepAlive(idle);
  }

  shutdown(how: Side): void {
    this.#wire.shutdown(how);
  }

  async close(): Promise<void> {
    await this.#wire.close();
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.close();
  }
}

/** Runs a call that gives a connection with TLS. */
export async function secureFrom(call: Call): Promise<TlsStream> {
  await answered(call);
  const stream = new TlsStream(call);
  call.end();
  return stream;
}
