// The error of `rt:nats` (037 FR-001).

/** Something that the client or the server could not do. */
export class NatsError extends Error {
  override readonly code: string;

  constructor(message: string, code: string) {
    super(message);
    this.name = "NatsError";
    this.code = code;
  }
}
