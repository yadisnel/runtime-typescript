// The refusals of the registry. `rt` shows their text to the person (RFC 9457, `detail`).
import { HttpError } from "rt:http";

export const BAD_REQUEST = 400;
const UNAUTHORIZED = 401;
const FORBIDDEN = 403;
const NOT_FOUND = 404;
const CONFLICT = 409;
const UNPROCESSABLE = 422;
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

/** For what works if it is sent again. */
export function busy(why: string): HttpError {
  return new HttpError(UNAVAILABLE, why, {
    expose: true,
    headers: [["retry-after", RETRY_SECONDS]],
  });
}
