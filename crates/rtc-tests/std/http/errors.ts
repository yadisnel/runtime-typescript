// `HttpError`: what it keeps of what it is given, and the statuses that it does not take.
import { HttpError } from "rt:http";

function shown(error: HttpError): string {
  const headers = [...error.headers].map(([name, value]) => `${name}=${value}`).join(";");
  const cause = error.cause instanceof Error ? error.cause.message : "none";
  return [error.name, error.code, error.status, error.message, error.expose, headers, cause].join("|");
}

function refused(status: i32): string {
  try {
    return shown(new HttpError(status));
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code} ${error.message}` : "another";
  }
}

/** Whether an error keeps `cause`, any value. */
function keeps(cause: unknown): string {
  const error = new HttpError(500, "out", { cause });
  return `${"cause" in error} ${error.cause === cause}`;
}

export function run(): string {
  const cause = new TypeError("inside");
  const error = new HttpError(404);
  return [
    shown(error),
    shown(new HttpError(409, "It is taken")),
    shown(new HttpError(500, "No store")),
    shown(new HttpError(503, "Later", { expose: true, headers: { "Retry-After": "5" }, cause })),
    shown(new HttpError(401, "Who?", { expose: false, headers: [["WWW-Authenticate", "Basic"]] })),
    shown(new HttpError(429, "Slow", { headers: new Headers({ "Retry-After": "1" }) })),
    refused(399),
    refused(600),
    `${error instanceof HttpError} ${error instanceof Error} ${String(new HttpError(400, "Bad"))}`,
    [keeps(5), keeps("text"), keeps(cause), keeps(undefined)].join(),
    `${"cause" in error} ${"cause" in new HttpError(400, "Bad", { expose: false })}`,
  ].join("\n");
}
