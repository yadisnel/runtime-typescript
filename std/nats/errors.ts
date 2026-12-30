// The error of `rt:nats` (037 FR-001).

/**
 * Something that the client or the server could not do.
 * @example
 * ```ts
 * function codeOf(error: unknown): string {
 *   return error instanceof NatsError ? error.code : "";
 * }
 * ```
 */
export class NatsError extends Error {
  override readonly code: string;

  constructor(message: string, code: string) {
    super(message);
    this.name = "NatsError";
    this.code = code;
  }
}
