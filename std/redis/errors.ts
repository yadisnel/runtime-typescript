// The error of `rt:redis` (037 FR-001).

/** A command that failed. */
export class RedisError extends Error {
  override readonly code: string;
  /** What the server said, as `WRONGTYPE Operation against a key…`, or an empty text when it said nothing. */
  readonly serverMessage: string;

  constructor(message: string, code: string, serverMessage: string) {
    super(message);
    this.name = "RedisError";
    this.code = code;
    this.serverMessage = serverMessage;
  }
}
