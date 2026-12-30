// `FnError` (044): an error that the client of a server function gets with its code and the fields that are wrong.
import { HashMap } from "../../collections/structures/hashmap.ts";
import { HttpError, type HttpErrorOptions } from "../../web/http_error.ts";
import type { ValidationError } from "../../web/texts.ts";

const BAD_REQUEST = 400;
const PROBLEM_TYPE = "application/problem+json";

/** What an `FnError` says besides its message. */
export interface FnErrorOptions extends HttpErrorOptions {
  /** What is wrong with each field of the input. */
  fields?: HashMap<string, string[]>;
}

/**
 * The error of a function of the server that the page gets, with its status, its code and its message.
 * @example
 * ```ts
 * const buy = action((_ctx, input: { amount: i32 }) => {
 *   if (input.amount > 10) throw new FnError(409, "ERR_NO_STOCK", "There are not so many.");
 *   return input.amount;
 * });
 * ```
 */
export class FnError extends HttpError {
  readonly fields: HashMap<string, string[]> | undefined;

  constructor(status: i32, code: string, message = "", options: FnErrorOptions = {}) {
    super(status, message, options);
    this.name = "FnError";
    this.code = code;
    this.fields = options.fields;
  }
}

/** The name of the field at `pointer`, a JSON pointer: `address.street` for `/address/street`. */
function fieldAt(pointer: string): string {
  const parts = pointer.split("/").slice(1);
  return parts.map((part) => part.replaceAll("~1", "/").replaceAll("~0", "~")).join(".");
}

/** What is wrong with each field of an input that is not of its type. */
function fieldsOf(error: ValidationError): HashMap<string, string[]> {
  const fields = new HashMap<string, string[]>();
  for (const { path, message } of error.issues) {
    fields.getOrInsert(fieldAt(path), () => []).push(message);
  }
  return fields;
}

export function invalid(error: ValidationError): FnError {
  const options = { fields: fieldsOf(error), cause: error };
  return new FnError(BAD_REQUEST, "ERR_VALIDATION", error.message, options);
}

/** `fields` as JSON. */
function jsonOf(fields: HashMap<string, string[]>): string {
  const all = [...fields].map(
    ([name, texts]) => `${JSON.stringify(name)}:${JSON.stringify(texts)}`,
  );
  return `{${all.join(",")}}`;
}

/** The document of an error that the client may read. */
export function documentOf(error: HttpError): string {
  const { status, message, code } = error;
  const known = JSON.stringify({ type: "about:blank", status, detail: message, code });
  const fields = error instanceof FnError ? error.fields : undefined;
  return fields === undefined ? known : `${known.slice(0, -1)},"fields":${jsonOf(fields)}}`;
}

/** The answer to the client runtime of an error that it may read. */
export function refusal(error: HttpError): Response {
  const headers = new Headers(error.headers);
  headers.set("content-type", PROBLEM_TYPE);
  return new Response(documentOf(error), { status: Number(error.status), headers });
}
