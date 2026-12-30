// `unix` of `rt:net` (032 FR-002).

import { CONNECT_UNIX, LISTEN_UNIX, netCall } from "./calls.ts";
import { listenerFrom, streamFrom, type TcpListener, type TcpStream } from "./stream.ts";

/**
 * Connects to a Unix socket.
 * @example
 * ```ts
 * async function tell(path: string): Promise<void> {
 *   await using stream = await unix.connect(path);
 *   await stream.write("reload");
 * }
 * ```
 */
export async function connect(path: string): Promise<TcpStream> {
  return await streamFrom(netCall(CONNECT_UNIX).text(path));
}

/**
 * Listens on a Unix socket.
 * @example
 * ```ts
 * async function serve(path: string): Promise<void> {
 *   using listener = unix.listen(path);
 *   await using stream = await listener.accept();
 *   await stream.write("hello");
 * }
 * ```
 */
export function listen(path: string): TcpListener {
  return listenerFrom(netCall(LISTEN_UNIX).text(path));
}
