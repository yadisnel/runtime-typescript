// `udp` of `rt:net` (032 FR-002).

import { BIND, netCall, whole } from "./calls.ts";
import { socketFrom, type UdpSocket } from "./datagrams.ts";
import { checkedPort } from "./errors.ts";

interface BindOptions {
  reusePort?: boolean;
  broadcast?: boolean;
}

/**
 * Opens a UDP socket; with port 0, on one that is free.
 * @example
 * ```ts
 * using socket = udp.bind("127.0.0.1", 0);
 * console.log(socket.localAddr.port > 0); // true
 * ```
 */
export function bind(address: string, port: i32, options: BindOptions = {}): UdpSocket {
  const call = netCall(BIND)
    .text(address)
    .number(whole(checkedPort(port)))
    .flag(options.reusePort ?? false)
    .flag(options.broadcast ?? false);
  return socketFrom(call);
}
