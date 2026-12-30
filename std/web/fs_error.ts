// The errors of `rt:fs` (031 FR-004), which `ctx.file` gives too (033 FR-009).
import type { Call } from "../lang/calls.ts";
import { wrapped } from "./native.ts";

const INVALID_PATH = "ERR_INVALID_PATH";

/**
 * An operation of the file system that failed.
 * @example
 * ```ts
 * try {
 *   await readText("/no/such/file");
 * } catch (error) {
 *   console.log(error instanceof FsError && error.code); // ENOENT
 * }
 * ```
 */
export class FsError extends Error {
  override readonly code: string;
  readonly path: string;
  readonly syscall: string;
  readonly errno: i32;

  constructor(message: string, code: string, path: string, syscall: string, errno: i32) {
    super(message);
    this.name = "FsError";
    this.code = code;
    this.path = path;
    this.syscall = syscall;
    this.errno = errno;
  }
}

export function invalidPath(): TypeError {
  const error = new TypeError("A path is empty or has a NUL byte");
  error.code = INVALID_PATH;
  return error;
}

/** The places of the texts of a failed answer. */
const MESSAGE = 0;
const CODE = 1;
const PATH = 2;
const SYSCALL = 3;

/** Why a call failed. */
export function errorOf(call: Call): Error {
  const code = call.textAt(CODE);
  if (code === INVALID_PATH) {
    return invalidPath();
  }
  const errno = wrapped<i64, i32>(call.numberAt(0));
  return new FsError(call.textAt(MESSAGE), code, call.textAt(PATH), call.textAt(SYSCALL), errno);
}
