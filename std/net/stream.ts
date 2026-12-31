// Connections and what takes them, over TCP and in the Unix domain.

import type { Bytes } from "../bytes/bytes.ts";
import type { Call } from "../lang/calls.ts";
import type { Duration } from "../time/duration.ts";
import {
  ACCEPT,
  addressAt,
  answered,
  answeredNow,
  CLOSE_LISTENER,
  doneNow,
  netCall,
  type SocketAddr,
} from "./calls.ts";
import { readableOf, writableOf } from "./streams.ts";
import { type Side, Wire } from "./wire.ts";

let connected: (id: i64, localAddr: SocketAddr, remoteAddr: SocketAddr) => TcpStream;
let listening: (id: i64, localAddr: SocketAddr) => TcpListener;
let numberOf: (stream: TcpStream) => i64;

/**
 * A connection.
 * @example
 * ```ts
 * using listener = tcp.listen("127.0.0.1", 0);
 * await using client = await tcp.connect("127.0.0.1", listener.localAddr.port);
 * await using served = await listener.accept();
 * await served.write("bye");
 * console.log((await client.read())?.toText()); // bye
 * ```
 */
export class TcpStream {
  readonly localAddr: SocketAddr;
  readonly remoteAddr: SocketAddr;
  readonly #wire: Wire;
  #readable: ReadableStream<Uint8Array> | undefined = undefined;
  #writable: WritableStream<Uint8Array> | undefined = undefined;

  static {
    connected = (id, localAddr, remoteAddr) => new TcpStream(id, localAddr, remoteAddr);
    numberOf = (stream) => stream.#wire.id;
  }

  private constructor(id: i64, localAddr: SocketAddr, remoteAddr: SocketAddr) {
    this.#wire = new Wire(id);
    this.localAddr = localAddr;
    this.remoteAddr = remoteAddr;
  }

  async read(buf?: Uint8Array): Promise<Bytes | null> {
    return await this.#wire.read(buf);
  }

  async write(data: Bytes | Uint8Array | string): Promise<void> {
    await this.#wire.write(data);
  }

  /** What arrives, as a stream that ends when the other side sends no more. */
  get readable(): ReadableStream<Uint8Array> {
    this.#readable ??= readableOf(this.#wire);
    return this.#readable;
  }

  /** What goes to the other side, as a stream whose end is that of what this one sends. */
  get writable(): WritableStream<Uint8Array> {
    this.#writable ??= writableOf(this.#wire);
    return this.#writable;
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

/** The number of a connection, for whoever takes it from the program. */
export function takenFrom(stream: TcpStream): i64 {
  return numberOf(stream);
}

/** Runs a call that gives a connection, unless `signal` stops it. */
export async function streamFrom(call: Call, signal?: AbortSignal): Promise<TcpStream> {
  await answered(call, signal);
  const stream = connected(call.numberAt(0), addressAt(call, 1, 0), addressAt(call, 3, 1));
  call.end();
  return stream;
}

/**
 * What takes the connections to an address.
 * @example
 * ```ts
 * using listener = tcp.listen("127.0.0.1", 0);
 * await using client = await tcp.connect("127.0.0.1", listener.localAddr.port);
 * await using served = await listener.accept();
 * await client.write("hello");
 * console.log((await served.read())?.toText()); // hello
 * ```
 */
export class TcpListener {
  readonly localAddr: SocketAddr;
  readonly #id: i64;
  #isClosed = false;

  static {
    listening = (id, localAddr) => new TcpListener(id, localAddr);
  }

  private constructor(id: i64, localAddr: SocketAddr) {
    this.#id = id;
    this.localAddr = localAddr;
  }

  async accept(): Promise<TcpStream> {
    return await streamFrom(netCall(ACCEPT).number(this.#id));
  }

  close(): void {
    this.#isClosed = true;
    doneNow(netCall(CLOSE_LISTENER).number(this.#id));
  }

  [Symbol.dispose](): void {
    this.close();
  }

  async *[Symbol.asyncIterator](): AsyncGenerator<TcpStream, void, unknown> {
    while (!this.#isClosed) {
      let stream: TcpStream;
      try {
        stream = await this.accept();
      } catch (error) {
        // `close` stops the call that waits.
        if (this.#isClosed) {
          return;
        }
        throw error;
      }
      yield stream;
    }
  }
}

/** Runs a call that gives a listener. */
export function listenerFrom(call: Call): TcpListener {
  answeredNow(call);
  const listener = listening(call.numberAt(0), addressAt(call, 1, 0));
  call.end();
  return listener;
}
