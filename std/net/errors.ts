// The errors of `rt:net` (032 FR-006).

import type { Call } from "../lang/calls.ts";

/**
 * An operation of the network that failed.
 * @example
 * ```ts
 * async function isOpen(host: string, port: i32): Promise<boolean> {
 *   try {
 *     await using _stream = await tcp.connect(host, port);
 *     return true;
 *   } catch (error) {
 *     if (error instanceof NetError) return false;
 *     throw error;
 *   }
 * }
 * ```
 */
export class NetError extends Error {
  override readonly code: string;
  readonly syscall: string;

  constructor(message: string, code: string, syscall: string) {
    super(message);
    this.name = "NetError";
    this.code = code;
    this.syscall = syscall;
  }
}

const LAST_PORT: i32 = 65535;

/** The same port, when there can be one with that number. */
export function checkedPort(port: i32): i32 {
  if (port < 0 || port > LAST_PORT) {
    const error = new RangeError(`A port is between 0 and ${LAST_PORT}, and this one is ${port}`);
    error.code = "ERR_SOCKET_BAD_PORT";
    throw error;
  }
  return port;
}

/** The places of the texts of a failed answer. */
const MESSAGE = 0;
const CODE = 1;
const SYSCALL = 2;

/** Why a call failed. */
export function errorOf(call: Call): NetError {
  return new NetError(call.textAt(MESSAGE), call.textAt(CODE), call.textAt(SYSCALL));
}
