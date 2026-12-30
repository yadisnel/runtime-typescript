// The error of `rt:storage` (051 FR-001).

/**
 * What a bucket or a transformation of an image could not do; `code` says why.
 * @example
 * ```ts
 * function codeOf(error: unknown): string {
 *   return error instanceof StorageError ? error.code : "";
 * }
 * ```
 */
export class StorageError extends Error {
  override readonly code: string;

  constructor(message: string, code: string) {
    super(message);
    this.name = "StorageError";
    this.code = code;
  }
}
