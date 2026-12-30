// `HttpError` of `rt:http` (033 FR-011): an error that is the answer to its request.
import type { Fields } from "./native.ts";

const FIRST = 400;
const FIRST_OF_SERVER = 500;
const INTERNAL_ERROR = 500;
const UNAVAILABLE = 503;
/** The code of the error of a core without memory (011 FR-012). */
const WITHOUT_MEMORY = "ERR_OUT_OF_MEMORY";
const LAST = 599;

/** The headers and the cause of an `HttpError`, and whether the client reads its message. */
export interface HttpErrorOptions {
  /** Whether the client reads the message: by default, that of an error of its own. */
  expose?: boolean;
  headers?: [string, string][] | Fields | Headers;
  cause?: Error;
}

function checked(status: i32): i32 {
  if (status < FIRST || status > LAST) {
    const error = new RangeError(
      `The status ${status} is not one of an error, from ${FIRST} to ${LAST}`,
    );
    error.code = "ERR_HTTP_STATUS";
    throw error;
  }
  return status;
}

/**
 * An error that answers the request with a status and a message.
 * @example
 * ```ts
 * import { HttpError } from "rt:http";
 * function found(name: string | undefined): string {
 *   if (name === undefined) throw new HttpError(404, "There is no such user.");
 *   return name;
 * }
 * ```
 */
export class HttpError extends Error {
  readonly status: i32;
  readonly expose: boolean;
  readonly headers: Headers;

  constructor(status: i32, message = "", options: HttpErrorOptions = {}) {
    super(message, options.cause === undefined ? undefined : { cause: options.cause });
    this.name = "HttpError";
    this.code = "ERR_HTTP";
    this.status = checked(status);
    this.expose = options.expose ?? status < FIRST_OF_SERVER;
    this.headers = new Headers(options.headers);
  }
}

/** The status of the answer to a request that ended with `error`. It allocates nothing, since the core may have no memory. */
export function statusOf(error: unknown): i32 {
  if (error instanceof HttpError) {
    return error.status;
  }
  return error instanceof RangeError && error.code === WITHOUT_MEMORY
    ? UNAVAILABLE
    : INTERNAL_ERROR;
}
