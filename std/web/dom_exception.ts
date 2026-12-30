// `DOMException` (`contracts/api-events-abort.md`).

/** The code of every `DOMException`: its `name` tells one from another (JD-120). */
const CODE = "ERR_DOM_EXCEPTION";

/**
 * The error of the APIs of the web; `name` says which one it is.
 * @example
 * ```ts
 * const error = new DOMException("It took too long.", "TimeoutError");
 * console.log(error.name); // TimeoutError
 * ```
 */
export class DOMException extends Error {
  constructor(message: string = "", name: string = "Error") {
    super(message);
    this.name = name;
    this.code = CODE;
  }

  get [Symbol.toStringTag](): string {
    return "DOMException";
  }
}
