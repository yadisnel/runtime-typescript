// `tcp` of `rt:net`.

import type { Duration } from "../time/duration.ts";
import { CONNECT, LISTEN, nanosOf, netCall, NONE, whole } from "./calls.ts";
import { checkedPort } from "./errors.ts";
import { listenerFrom, streamFrom, type TcpListener, type TcpStream } from "./stream.ts";

interface ConnectOptions {
  timeout?: Duration;
  noDelay?: boolean;
  keepAlive?: Duration;
  signal?: AbortSignal;
  localAddress?: string;
}

interface ListenOptions {
  backlog?: i32;
  steer?: "cpu" | "hash";
}

/**
 * Opens a TCP connection.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * async function ask(host: string): Promise<string | undefined> {
 *   await using stream = await tcp.connect(host, 7, { timeout: Duration.seconds(2) });
 *   await stream.write("hello");
 *   return (await stream.read())?.toText();
 * }
 * ```
 */
export async function connect(host: string, port: i32, options: ConnectOptions = {}): Promise<
  TcpStream
> {
  const call = netCall(CONNECT)
    .text(host)
    .number(whole(checkedPort(port)))
    .number(nanosOf(options.timeout))
    .text(options.localAddress ?? "")
    .flag(options.noDelay ?? true)
    .number(nanosOf(options.keepAlive));
  return await streamFrom(call, options.signal);
}

/**
 * Listens for TCP connections; with port 0, on one that is free.
 * @example
 * ```ts
 * using listener = tcp.listen("127.0.0.1", 0);
 * console.log(listener.localAddr.port > 0); // true
 * ```
 */
export function listen(address: string, port: i32, options: ListenOptions = {}): TcpListener {
  const backlog = options.backlog;
  const call = netCall(LISTEN)
    .text(address)
    .number(whole(checkedPort(port)))
    .number(backlog === undefined ? NONE : whole(backlog))
    .flag(options.steer === "hash");
  return listenerFrom(call);
}
