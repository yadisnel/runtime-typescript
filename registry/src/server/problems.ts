// The refusals of the registry. `rt` shows their text to the person (RFC 9457, `detail`).
import { FnError, HttpError } from "rt:http";

export const BAD_REQUEST = 400;
const UNAUTHORIZED = 401;
const FORBIDDEN = 403;
const NOT_FOUND = 404;
const CONFLICT = 409;
const UNPROCESSABLE = 422;
const TOO_MANY = 429;
const UNAVAILABLE = 503;
/** For the answers that have a secret. */
export const NOT_STORED: [string, string][] = [["cache-control", "no-store"]];
const RETRY_SECONDS = "30";

export function badRequest(why: string): HttpError {
  return new HttpError(BAD_REQUEST, why);
}

/** For a token that the registry does not know, or that ended. */
export function unknownCaller(why: string): HttpError {
  return new HttpError(UNAUTHORIZED, why, { headers: [["www-authenticate", "Bearer"]] });
}

export function forbidden(why: string): HttpError {
  return new HttpError(FORBIDDEN, why);
}

export function notFound(what: string): HttpError {
  return new HttpError(NOT_FOUND, `the registry does not have ${what}`);
}

export function conflict(why: string): HttpError {
  return new HttpError(CONFLICT, why);
}

export function unprocessable(why: string): HttpError {
  return new HttpError(UNPROCESSABLE, why);
}

export function tooMany(why: string): HttpError {
  return new HttpError(TOO_MANY, why);
}

/** For what works if it is sent again. */
export function busy(why: string): HttpError {
  return new HttpError(UNAVAILABLE, why, {
    expose: true,
    headers: [["retry-after", RETRY_SECONDS]],
  });
}

/** What a form or a button says of a refusal of the registry. */
export function refused(status: i32, why: string): FnError {
  return new FnError(status, "ERR_REGISTRY", why);
}

/** Does `work`, and says in the language of the page why the registry refuses it. */
export async function explained<T>(
  work: Promise<T>,
  reasons: readonly [status: number, why: string][],
): Promise<T> {
  try {
    return await work;
  } catch (error) {
    const reason = error instanceof HttpError
      ? reasons.find(([status]) => status === Number(error.status))
      : undefined;
    if (error instanceof HttpError && reason !== undefined) {
      throw refused(error.status, reason[1]);
    }
    throw error;
  }
}
