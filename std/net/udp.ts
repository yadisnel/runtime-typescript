// `udp` of `rt:net` (032 FR-002).

import { BIND, netCall, whole } from "./calls.ts";
import { socketFrom, type UdpSocket } from "./datagrams.ts";
import { checkedPort } from "./errors.ts";

interface BindOptions {
  reusePort?: boolean;
  broadcast?: boolean;
}

export function bind(address: string, port: i32, options: BindOptions = {}): UdpSocket {
  const call = netCall(BIND)
    .text(address)
    .number(whole(checkedPort(port)))
    .flag(options.reusePort ?? false)
    .flag(options.broadcast ?? false);
  return socketFrom(call);
}
