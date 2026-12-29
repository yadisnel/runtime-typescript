// The error of `rt:storage` (051 FR-001).

export class StorageError extends Error {
  override readonly code: string;

  constructor(message: string, code: string) {
    super(message);
    this.name = "StorageError";
    this.code = code;
  }
}
