// What a client reads of a query or a body that is not of its type (033 FR-008): a problem of RFC 9457 with a list.
import { HttpError } from "./http_error.ts";
import type { ValidationError } from "./texts.ts";

const BAD_REQUEST = 400;
const TITLE = "Bad Request";

/** One thing that is wrong. */
export interface ProblemItem {
  /** Where it is, as a JSON pointer: the empty string for the whole value. */
  readonly pointer: string;
  readonly code: string;
  readonly detail: string;
}

/** The error of a request whose query or body is not of the type that the program asks for. */
export class InputError extends HttpError {
  readonly errors: readonly ProblemItem[];

  constructor(cause: ValidationError) {
    super(BAD_REQUEST, cause.message, { cause });
    this.name = "InputError";
    this.errors = cause.issues.map(({ path, code, message }) => ({
      pointer: path,
      code,
      detail: message,
    }));
  }

  /** The document that the client gets. */
  document(): string {
    const { errors } = this;
    return JSON.stringify({ type: "about:blank", title: TITLE, status: BAD_REQUEST, errors });
  }
}
