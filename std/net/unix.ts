// `unix` of `rt:net` (032 FR-002).

import { CONNECT_UNIX, LISTEN_UNIX, netCall } from "./calls.ts";
import { listenerFrom, streamFrom, type TcpListener, type TcpStream } from "./stream.ts";

export async function connect(path: string): Promise<TcpStream> {
  return await streamFrom(netCall(CONNECT_UNIX).text(path));
}

export function listen(path: string): TcpListener {
  return listenerFrom(netCall(LISTEN_UNIX).text(path));
}
