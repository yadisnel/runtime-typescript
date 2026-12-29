// `tcp` of `rt:net` (032 FR-002).

import type { Duration } from "../time/duration.ts";
import { CONNECT, LISTEN, nanosOf, netCall, NONE, whole } from "./calls.ts";
import { checkedPort } from "./errors.ts";
import { listenerFrom, streamFrom, type TcpListener, type TcpStream } from "./stream.ts";

interface ConnectOptions {
  timeout?: Duration;
  noDelay?: boolean;
  keepAlive?: Duration;
  localAddress?: string;
}

interface ListenOptions {
  backlog?: i32;
  steer?: "cpu" | "hash";
}

export async function connect(host: string, port: i32, options: ConnectOptions = {}): Promise<
  TcpStream,
> {
  const call = netCall(CONNECT)
    .text(host)
    .number(whole(checkedPort(port)))
    .number(nanosOf(options.timeout))
    .text(options.localAddress ?? "")
    .flag(options.noDelay ?? true)
    .number(nanosOf(options.keepAlive));
  return await streamFrom(call);
}

export function listen(address: string, port: i32, options: ListenOptions = {}): TcpListener {
  const backlog = options.backlog;
  const call = netCall(LISTEN)
    .text(address)
    .number(whole(checkedPort(port)))
    .number(backlog === undefined ? NONE : whole(backlog))
    .flag(options.steer === "hash");
  return listenerFrom(call);
}
