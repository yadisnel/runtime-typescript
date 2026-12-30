/** What is wrong with a token. */
type JwtErrorCode =
  | "ERR_JWT_MALFORMED"
  | "ERR_JWT_ALGORITHM"
  | "ERR_JWT_SIGNATURE"
  | "ERR_JWT_EXPIRED"
  | "ERR_JWT_NOT_YET_VALID"
  | "ERR_JWT_CLAIM";

/**
 * The error of a token that is refused. No message has a part of the token or of a key.
 * @example
 * ```ts
 * function reasonOf(error: unknown): string {
 *   return error instanceof JwtError ? error.code : "";
 * }
 * ```
 */
export class JwtError extends Error {
  override code: string;

  constructor(message: string, code: JwtErrorCode) {
    super(message);
    this.name = "JwtError";
    this.code = code;
  }
}
