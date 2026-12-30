// The error of `rt:mail` (050 FR-002).

/**
 * A message that did not go.
 * @example
 * ```ts
 * function mayTryAgain(error: unknown): boolean {
 *   return error instanceof MailError && error.isTransient;
 * }
 * ```
 */
export class MailError extends Error {
  override readonly code: string;
  /** What the server answered, as 550, or 0 when the error is not one of its answers. */
  readonly status: i32;

  constructor(message: string, code: string, status: i32) {
    super(message);
    this.name = "MailError";
    this.code = code;
    this.status = status;
  }

  /** Whether the server says that the same message may go later. */
  get isTransient(): boolean {
    return this.status >= 400 && this.status < 500;
  }
}
