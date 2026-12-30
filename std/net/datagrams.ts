// Sockets of datagrams (032 FR-002).

import { type Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import type { Call } from "../lang/calls.ts";
import {
  addressAt,
  answered,
  answeredNow,
  CLOSE_DATAGRAMS,
  CONNECT_DATAGRAMS,
  done,
  doneNow,
  netCall,
  RECEIVE,
  SEND,
  SET_BROADCAST,
  SET_MEMBER,
  SET_TTL,
  type SocketAddr,
  whole,
} from "./calls.ts";
import { checkedPort } from "./errors.ts";

interface Datagram {
  data: Bytes;
  from: SocketAddr;
}

let bound: (id: i64, localAddr: SocketAddr) => UdpSocket;

/**
 * A socket that sends and gets datagrams.
 * @example
 * ```ts
 * import { Bytes } from "rt:bytes";
 * using socket = udp.bind("127.0.0.1", 0);
 * await socket.send(Bytes.from("hello"), "127.0.0.1", socket.localAddr.port);
 * const { data } = await socket.recv();
 * console.log(data.toText()); // hello
 * ```
 */
export class UdpSocket {
  readonly localAddr: SocketAddr;
  readonly #id: i64;

  static {
    bound = (id, localAddr) => new UdpSocket(id, localAddr);
  }

  private constructor(id: i64, localAddr: SocketAddr) {
    this.#id = id;
    this.localAddr = localAddr;
  }

  #call(operation: i64): Call {
    return netCall(operation).number(this.#id);
  }

  async send(data: Bytes | Uint8Array, host: string, port: i32): Promise<void> {
    const call = this.#call(SEND).text(host).number(whole(checkedPort(port)));
    await done(call.bytes(partOfAny(data)));
  }

  async recv(): Promise<Datagram> {
    const call = await answered(this.#call(RECEIVE));
    const data = bytesOver({ bytes: call.bytesAt(0), start: 0, length: call.numberAt(0) });
    const from = addressAt(call, 1, 0);
    call.end();
    return { data, from };
  }

  async connect(host: string, port: i32): Promise<void> {
    const call = this.#call(CONNECT_DATAGRAMS).text(host);
    await done(call.number(whole(checkedPort(port))));
  }

  joinMulticast(group: string, iface: string = ""): void {
    doneNow(this.#call(SET_MEMBER).text(group).text(iface).flag(true));
  }

  leaveMulticast(group: string, iface: string = ""): void {
    doneNow(this.#call(SET_MEMBER).text(group).text(iface).flag(false));
  }

  setBroadcast(on: boolean): void {
    doneNow(this.#call(SET_BROADCAST).flag(on));
  }

  setTtl(ttl: i32): void {
    doneNow(this.#call(SET_TTL).number(whole(ttl)));
  }

  close(): void {
    doneNow(this.#call(CLOSE_DATAGRAMS));
  }

  [Symbol.dispose](): void {
    this.close();
  }
}

/** Runs a call that gives a socket. */
export function socketFrom(call: Call): UdpSocket {
  answeredNow(call);
  const socket = bound(call.numberAt(0), addressAt(call, 1, 0));
  call.end();
  return socket;
}
